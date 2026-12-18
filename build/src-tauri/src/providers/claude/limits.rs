//! Claude plan limits (Pro and Max). Claude has no official limits feed, so this
//! reads the same usage page Claude Code's /usage command shows, using the
//! sign-in Claude Code already keeps on this computer. Nothing is refreshed or
//! written: if the sign-in has expired, opening Claude Code renews it.

use crate::providers::{LimitReading, SourceError};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

const URL: &str = "https://api.anthropic.com/api/oauth/usage";

fn credential_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(v) = std::env::var("CLAUDE_CONFIG_DIR") {
        for part in v.split(',') {
            if !part.trim().is_empty() {
                out.push(PathBuf::from(part.trim()).join(".credentials.json"));
            }
        }
    }
    if let Some(home) = dirs::home_dir() {
        out.push(home.join(".claude").join(".credentials.json"));
    }
    out
}

#[cfg(target_os = "macos")]
fn keychain_credentials() -> Option<String> {
    let out = std::process::Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", "Claude Code-credentials", "-w"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?;
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[cfg(not(target_os = "macos"))]
fn keychain_credentials() -> Option<String> {
    None
}

fn access_token() -> Result<String, SourceError> {
    let mut texts: Vec<String> = Vec::new();
    if let Some(k) = keychain_credentials() {
        texts.push(k);
    }
    for f in credential_files() {
        if let Ok(t) = std::fs::read_to_string(f) {
            texts.push(t);
        }
    }
    if texts.is_empty() {
        return Err(SourceError::NeedsSignIn(
            "Claude Code isn't signed in on this computer. Sign in to Claude Code with your Claude account and limits appear here.".into(),
        ));
    }
    let now_ms = chrono::Utc::now().timestamp_millis();
    let mut expired = false;
    for t in texts {
        let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
        let Some(o) = v.get("claudeAiOauth") else { continue };
        let Some(token) = o.get("accessToken").and_then(|x| x.as_str()) else { continue };
        let expires = o.get("expiresAt").and_then(|x| x.as_i64()).unwrap_or(i64::MAX);
        if expires <= now_ms {
            expired = true;
            continue;
        }
        return Ok(token.to_string());
    }
    Err(SourceError::NeedsSignIn(if expired {
        "Your Claude sign-in on this computer has expired. Open Claude Code once and limits come back on their own.".into()
    } else {
        "Claude Code is signed in with an API key, not a Claude account, so there are no plan limits to show.".into()
    }))
}

pub fn read() -> Result<Vec<LimitReading>, SourceError> {
    let token = access_token()?;
    let http = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("token-tracker/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| SourceError::Other(e.to_string()))?;
    let resp = http
        .get(URL)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("Accept", "application/json")
        .send()
        .map_err(|e| SourceError::Network(format!("Could not reach Claude: {e}")))?;
    let status = resp.status();
    if status == 401 {
        return Err(SourceError::NeedsSignIn(
            "Claude did not accept the sign-in on this computer. Open Claude Code once and limits come back on their own.".into(),
        ));
    }
    if !status.is_success() {
        return Err(SourceError::Other(format!("Claude's usage page answered {status}. Trying again in 5 minutes.")));
    }
    let v: Value = resp.json().map_err(|e| SourceError::Other(format!("Could not read Claude's usage page: {e}")))?;
    Ok(parse(&v))
}

/// Turns the usage page into limits. Any entry shaped like
/// `{ "utilization": 38.0, "resets_at": "..." }` is a limit, so new limits
/// appear without a code change.
pub fn parse(v: &Value) -> Vec<LimitReading> {
    let Some(obj) = v.as_object() else { return Vec::new() };
    let mut out: Vec<LimitReading> = Vec::new();
    for (id, entry) in obj {
        let Some(util) = entry.get("utilization").and_then(|u| u.as_f64()) else { continue };
        let resets_at = match entry.get("resets_at") {
            Some(Value::String(s)) => chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp()),
            Some(Value::Number(n)) => n.as_i64().map(|x| if x > 100_000_000_000 { x / 1000 } else { x }),
            _ => None,
        };
        let (name, window) = name_for(id);
        out.push(LimitReading { id: id.clone(), name, window_secs: window, used_pct: util.clamp(0.0, 100.0), resets_at });
    }
    out.sort_by_key(|l| (order(&l.id), l.id.clone()));
    out
}

fn order(id: &str) -> u8 {
    match id {
        "five_hour" => 0,
        "seven_day" => 1,
        _ if id.starts_with("five_hour") => 2,
        _ if id.starts_with("seven_day") => 3,
        _ => 4,
    }
}

fn title(s: &str) -> String {
    s.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn name_for(id: &str) -> (String, Option<i64>) {
    const H5: i64 = 5 * 3600;
    const D7: i64 = 7 * 86400;
    match id {
        "five_hour" => ("Current session".into(), Some(H5)),
        "seven_day" => ("This week, all models".into(), Some(D7)),
        "seven_day_oauth_apps" => ("This week, other apps".into(), Some(D7)),
        _ => {
            if let Some(rest) = id.strip_prefix("seven_day_") {
                (format!("This week, {} only", title(rest)), Some(D7))
            } else if let Some(rest) = id.strip_prefix("five_hour_") {
                (format!("Current session, {} only", title(rest)), Some(H5))
            } else {
                (title(id), None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_limits_and_skips_empty_ones() {
        let v: Value = serde_json::from_str(
            r#"{
              "five_hour": {"utilization": 62.0, "resets_at": "2026-12-07T23:40:00+00:00"},
              "seven_day": {"utilization": 71.0, "resets_at": "2026-12-09T09:00:00+00:00"},
              "seven_day_opus": {"utilization": 38.0, "resets_at": null},
              "seven_day_oauth_apps": null,
              "extra_usage": {"is_enabled": false}
            }"#,
        )
        .unwrap();
        let l = parse(&v);
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].name, "Current session");
        assert_eq!(l[0].window_secs, Some(5 * 3600));
        assert_eq!(l[1].name, "This week, all models");
        assert_eq!(l[2].name, "This week, Opus only");
        assert_eq!(l[2].resets_at, None);
        assert!((l[1].used_pct - 71.0).abs() < 1e-9);
    }
}
