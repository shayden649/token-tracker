//! Anthropic's usage report for API use (Claude Console), read with an admin key.
//! Uses the hourly `usage_report/messages` endpoint, which covers today's tokens
//! with about a 30-minute delay. Rows are stored for machine "account" because
//! API use belongs to the account, not to one computer.

use crate::providers::{ReadContext, SourceError};
use crate::store::{now_ms, Store, UsageRow};
use chrono::{DateTime, Duration, SecondsFormat, TimeZone, Utc};
use serde::Deserialize;
use std::time::Duration as StdDuration;

const URL: &str = "https://api.anthropic.com/v1/organizations/usage_report/messages";
const FETCHED_TO: &str = "claude_account_fetched_to";
pub const SOURCE: &str = "API";

#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    data: Vec<Bucket>,
    #[serde(default)]
    has_more: bool,
    next_page: Option<String>,
}

#[derive(Deserialize)]
struct Bucket {
    starting_at: String,
    #[serde(default)]
    results: Vec<Result_>,
}

#[derive(Deserialize, Default)]
struct Result_ {
    #[serde(default)]
    uncached_input_tokens: i64,
    #[serde(default)]
    output_tokens: i64,
    #[serde(default)]
    cache_read_input_tokens: i64,
    cache_creation: Option<CacheCreation>,
    model: Option<String>,
}

#[derive(Deserialize, Default)]
struct CacheCreation {
    #[serde(default)]
    ephemeral_5m_input_tokens: i64,
    #[serde(default)]
    ephemeral_1h_input_tokens: i64,
}

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .timeout(StdDuration::from_secs(30))
        .user_agent(concat!("token-tracker/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
}

fn rfc3339(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn fetch(key: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<UsageRow>, SourceError> {
    let http = client();
    let mut rows = Vec::new();
    let mut page: Option<String> = None;
    for _ in 0..60 {
        let mut q: Vec<(&str, String)> = vec![
            ("starting_at", rfc3339(from)),
            ("ending_at", rfc3339(to)),
            ("bucket_width", "1h".into()),
            ("group_by[]", "model".into()),
            ("limit", "168".into()),
        ];
        if let Some(p) = &page {
            q.push(("page", p.clone()));
        }
        let resp = http
            .get(URL)
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .query(&q)
            .send()
            .map_err(|e| SourceError::Network(format!("Could not reach Anthropic: {e}")))?;
        let status = resp.status();
        if status == 401 || status == 403 {
            return Err(SourceError::KeyRefused(
                "Anthropic said the key is not valid. Paste a new admin key from the Claude Console.".into(),
            ));
        }
        if status == 429 {
            return Err(SourceError::Network("Anthropic asked to slow down. Trying again later.".into()));
        }
        if !status.is_success() {
            let body = resp.text().unwrap_or_default();
            return Err(SourceError::Other(format!("Anthropic's usage report answered {status}: {}", body.chars().take(200).collect::<String>())));
        }
        let report: Report = resp
            .json()
            .map_err(|e| SourceError::Other(format!("Could not read Anthropic's usage report: {e}")))?;
        for b in report.data {
            let Ok(start) = DateTime::parse_from_rfc3339(&b.starting_at) else { continue };
            let hour = start.timestamp() - start.timestamp().rem_euclid(3600);
            for r in b.results {
                let cc = r.cache_creation.unwrap_or_default();
                let row = UsageRow {
                    machine: "account".into(),
                    provider: "claude".into(),
                    source: SOURCE.into(),
                    model: super::logs::normalize_model(r.model.as_deref().unwrap_or("unknown")),
                    hour,
                    input: r.uncached_input_tokens,
                    output: r.output_tokens,
                    cache_write_5m: cc.ephemeral_5m_input_tokens,
                    cache_write_1h: cc.ephemeral_1h_input_tokens,
                    cache_read: r.cache_read_input_tokens,
                    updated: 0,
                };
                if row.input + row.output + row.cache_write_5m + row.cache_write_1h + row.cache_read > 0 {
                    rows.push(row);
                }
            }
        }
        if report.has_more && report.next_page.is_some() {
            page = report.next_page;
        } else {
            break;
        }
    }
    Ok(rows)
}

fn floor_hour(t: DateTime<Utc>) -> DateTime<Utc> {
    Utc.timestamp_opt(t.timestamp() - t.timestamp().rem_euclid(3600), 0).unwrap()
}

pub fn check_key(key: &str) -> Result<(), SourceError> {
    let to = floor_hour(Utc::now());
    fetch(key, to - Duration::hours(2), to).map(|_| ())
}

pub fn read(ctx: &ReadContext, key: &str) -> Result<usize, SourceError> {
    let to = floor_hour(Utc::now());
    let fetched_to = ctx.store.lock().unwrap().meta_i64(FETCHED_TO);
    // First time: the last 60 days. After that: the last 2 days again, because
    // late data can still land in recent hours.
    let from = match fetched_to {
        Some(t) => Utc.timestamp_opt(t, 0).unwrap() - Duration::days(2),
        None => to - Duration::days(60),
    };
    let rows = fetch(key, from, to)?;
    let mut store = ctx.store.lock().unwrap();
    let tx = store.transaction().map_err(SourceError::from)?;
    let now = now_ms();
    let mut changed = 0;
    for r in &rows {
        if Store::put_row(&tx, r, now).map_err(SourceError::from)? {
            changed += 1;
        }
    }
    tx.commit().map_err(|e| SourceError::Other(e.to_string()))?;
    store.set_meta(FETCHED_TO, &to.timestamp().to_string()).map_err(SourceError::from)?;
    Ok(changed)
}
