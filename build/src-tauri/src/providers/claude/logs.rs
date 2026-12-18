//! Reads Claude Code session logs (`~/.claude/projects/**/*.jsonl`).
//!
//! Each assistant reply carries a `usage` block. One reply is written to the log
//! once per content block (and again when a session is resumed), always with the
//! same numbers, so each reply is counted once by its message id + request id.
//! Files are read incrementally: only the bytes added since the last read.

use crate::providers::{ReadContext, ScanProgress, SourceError};
use crate::store::{now_ms, RowKey, Store, Tokens};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const PROVIDER: &str = "claude";

/// Folders Claude Code may keep its logs in.
pub fn log_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(v) = std::env::var("CLAUDE_CONFIG_DIR") {
        for part in v.split([',', if cfg!(windows) { ';' } else { ':' }]) {
            let part = part.trim();
            if !part.is_empty() {
                roots.push(PathBuf::from(part).join("projects"));
            }
        }
    }
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".claude").join("projects"));
        roots.push(home.join(".config").join("claude").join("projects"));
    }
    let mut seen = Vec::new();
    roots
        .into_iter()
        .filter(|p| p.is_dir())
        .filter(|p| {
            let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
            if seen.contains(&canon) {
                false
            } else {
                seen.push(canon);
                true
            }
        })
        .collect()
}

pub fn list_log_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in log_roots() {
        walk(&root, 0, &mut out);
    }
    out.sort();
    out
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 10 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let path = entry.path();
        if ft.is_dir() {
            walk(&path, depth + 1, out);
        } else if ft.is_file() && path.extension().is_some_and(|e| e == "jsonl") {
            out.push(path);
        }
    }
}

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    timestamp: Option<String>,
    #[serde(rename = "requestId")]
    request_id: Option<String>,
    uuid: Option<String>,
    entrypoint: Option<String>,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Usage>,
}

#[derive(Deserialize, Default)]
struct Usage {
    #[serde(default)]
    input_tokens: i64,
    #[serde(default)]
    output_tokens: i64,
    #[serde(default)]
    cache_creation_input_tokens: i64,
    #[serde(default)]
    cache_read_input_tokens: i64,
    cache_creation: Option<CacheCreation>,
    speed: Option<String>,
}

#[derive(Deserialize, Default)]
struct CacheCreation {
    #[serde(default)]
    ephemeral_5m_input_tokens: i64,
    #[serde(default)]
    ephemeral_1h_input_tokens: i64,
}

/// One reply found in a log.
#[derive(Debug, PartialEq)]
pub struct Found {
    pub dedupe_key: String,
    pub source: String,
    pub model: String,
    pub hour: i64,
    pub tokens: Tokens,
}

/// Turns one log line into a reply, or None if the line holds no usage.
pub fn parse_line(line: &[u8]) -> Option<Found> {
    // Cheap check first: most lines are not assistant replies.
    if memchr::memmem::find(line, b"\"usage\"").is_none() || memchr::memmem::find(line, b"assistant").is_none() {
        return None;
    }
    let l: Line = serde_json::from_slice(line).ok()?;
    if l.kind.as_deref() != Some("assistant") {
        return None;
    }
    let msg = l.message?;
    let usage = msg.usage?;
    let model = msg.model.unwrap_or_default();
    if model.is_empty() || model.starts_with('<') {
        return None; // "<synthetic>" replies are made up by Claude Code, not billed
    }
    let ts = chrono::DateTime::parse_from_rfc3339(l.timestamp.as_deref()?).ok()?;
    let hour = ts.timestamp() - ts.timestamp().rem_euclid(3600);

    let cc = usage.cache_creation.unwrap_or_default();
    let split = cc.ephemeral_5m_input_tokens + cc.ephemeral_1h_input_tokens;
    let (cw5, cw1h) = if split > 0 {
        let rest = (usage.cache_creation_input_tokens - split).max(0);
        (cc.ephemeral_5m_input_tokens + rest, cc.ephemeral_1h_input_tokens)
    } else {
        (usage.cache_creation_input_tokens, 0)
    };
    let tokens = Tokens {
        input: usage.input_tokens.max(0),
        output: usage.output_tokens.max(0),
        cache_write_5m: cw5.max(0),
        cache_write_1h: cw1h.max(0),
        cache_read: usage.cache_read_input_tokens.max(0),
    };
    if tokens.total() == 0 {
        return None;
    }
    let mut model = normalize_model(&model);
    if usage.speed.as_deref() == Some("fast") {
        model.push_str("-fast");
    }
    let dedupe_key = match (msg.id, l.request_id) {
        (Some(id), Some(req)) => format!("claude:{id}:{req}"),
        (Some(id), None) => format!("claude:{id}"),
        _ => format!("claude:uuid:{}", l.uuid?),
    };
    Some(Found { dedupe_key, source: source_name(l.entrypoint.as_deref()), model, hour, tokens })
}

/// Drops a trailing date from a model id: claude-opus-4-5-20251101 -> claude-opus-4-5.
pub fn normalize_model(model: &str) -> String {
    let m = model.trim();
    if let Some((head, tail)) = m.rsplit_once('-') {
        if tail.len() == 8 && tail.chars().all(|c| c.is_ascii_digit()) {
            return head.to_string();
        }
    }
    m.to_string()
}

/// Which tool the reply came from, named for people.
pub fn source_name(entrypoint: Option<&str>) -> String {
    match entrypoint.unwrap_or("") {
        "claude-desktop" => "Claude desktop app".into(),
        "cli" => "Claude Code CLI".into(),
        "claude-vscode" | "vscode" => "VS Code".into(),
        "claude-jetbrains" | "jetbrains" => "JetBrains".into(),
        "sdk-cli" | "sdk-ts" | "sdk-py" | "sdk" => "Agent SDK".into(),
        "github-action" | "claude-code-github-action" => "GitHub Actions".into(),
        "" => "Claude Code".into(),
        other => other
            .split(['-', '_'])
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// Reads whatever was added to the logs since the last read.
pub fn read_new(ctx: &ReadContext) -> Result<usize, SourceError> {
    let files = list_log_files();
    if files.is_empty() {
        return Err(SourceError::NotFound(
            "No Claude Code session logs on this computer yet. Use Claude Code once and they appear here.".into(),
        ));
    }
    let total = files.len();
    let mut new_messages = 0usize;
    (ctx.progress)(ScanProgress { files_done: 0, files_total: total, new_messages: 0 });

    for (i, path) in files.iter().enumerate() {
        match read_file(ctx, path) {
            Ok(n) => new_messages += n,
            Err(e) => eprintln!("skipping {}: {e}", path.display()),
        }
        (ctx.progress)(ScanProgress { files_done: i + 1, files_total: total, new_messages });
    }
    Ok(new_messages)
}

fn read_file(ctx: &ReadContext, path: &Path) -> anyhow::Result<usize> {
    let key = path.to_string_lossy().to_string();
    let size = std::fs::metadata(path)?.len() as i64;
    let mut offset = {
        let store = ctx.store.lock().unwrap();
        store.file_state(&key)?.map(|s| s.offset).unwrap_or(0)
    };
    if size < offset {
        offset = 0; // the file was replaced; the seen keys stop double counting
    }
    if size == offset {
        return Ok(0);
    }

    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset as u64))?;
    let mut reader = BufReader::with_capacity(1 << 16, file);
    let mut found = Vec::new();
    let mut consumed = offset;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = reader.read_until(b'\n', &mut buf)?;
        if n == 0 || buf.last() != Some(&b'\n') {
            break; // end of file, or a line still being written
        }
        consumed += n as i64;
        if let Some(f) = parse_line(&buf) {
            found.push(f);
        }
    }

    let mut store = ctx.store.lock().unwrap();
    let tx = store.transaction()?;
    let mut sums: HashMap<RowKey, Tokens> = HashMap::new();
    let mut new_count = 0;
    for f in &found {
        if Store::mark_seen(&tx, &f.dedupe_key)? {
            new_count += 1;
            let k = RowKey {
                machine: ctx.machine_id.to_string(),
                provider: PROVIDER.into(),
                source: f.source.clone(),
                model: f.model.clone(),
                hour: f.hour,
            };
            sums.entry(k).or_default().add(&f.tokens);
        }
    }
    let now = now_ms();
    for (k, t) in &sums {
        Store::add_tokens(&tx, k, t, now)?;
    }
    Store::set_file_state(&tx, &key, size, consumed)?;
    tx.commit()?;
    Ok(new_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = r#"{"type":"assistant","timestamp":"2026-12-07T14:35:10.123Z","requestId":"req_1","uuid":"u1","entrypoint":"claude-desktop","message":{"id":"msg_1","model":"claude-opus-5-5","usage":{"input_tokens":12,"output_tokens":340,"cache_creation_input_tokens":1000,"cache_read_input_tokens":50000,"cache_creation":{"ephemeral_5m_input_tokens":0,"ephemeral_1h_input_tokens":1000},"speed":"standard"}}}"#;

    #[test]
    fn parses_an_assistant_line() {
        let f = parse_line(LINE.as_bytes()).unwrap();
        assert_eq!(f.dedupe_key, "claude:msg_1:req_1");
        assert_eq!(f.source, "Claude desktop app");
        assert_eq!(f.model, "claude-opus-5-5");
        assert_eq!(f.hour, chrono::DateTime::parse_from_rfc3339("2026-12-07T14:00:00Z").unwrap().timestamp());
        assert_eq!(f.tokens.cache_write_1h, 1000);
        assert_eq!(f.tokens.cache_write_5m, 0);
        assert_eq!(f.tokens.total(), 12 + 340 + 1000 + 50000);
    }

    #[test]
    fn fast_mode_gets_its_own_model() {
        let line = LINE.replace("\"standard\"", "\"fast\"");
        assert_eq!(parse_line(line.as_bytes()).unwrap().model, "claude-opus-5-5-fast");
    }

    #[test]
    fn ignores_other_lines() {
        assert!(parse_line(br#"{"type":"user","message":{"content":"hi"}}"#).is_none());
        let synthetic = LINE.replace("claude-opus-5-5", "<synthetic>");
        assert!(parse_line(synthetic.as_bytes()).is_none());
    }

    #[test]
    fn unsplit_cache_writes_count_as_five_minute() {
        let line = LINE.replace(r#","cache_creation":{"ephemeral_5m_input_tokens":0,"ephemeral_1h_input_tokens":1000}"#, "");
        let f = parse_line(line.as_bytes()).unwrap();
        assert_eq!(f.tokens.cache_write_5m, 1000);
        assert_eq!(f.tokens.cache_write_1h, 0);
    }

    #[test]
    fn model_dates_are_dropped() {
        assert_eq!(normalize_model("claude-opus-4-5-20251101"), "claude-opus-4-5");
        assert_eq!(normalize_model("claude-opus-5-5"), "claude-opus-5-5");
    }

    #[test]
    fn source_names() {
        assert_eq!(source_name(Some("cli")), "Claude Code CLI");
        assert_eq!(source_name(Some("t3-code")), "T3 Code");
        assert_eq!(source_name(None), "Claude Code");
    }
}
