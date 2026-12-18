//! Sync between computers through the user's own Cloudflare Worker.
//!
//! The sync address holds the Worker's address and a private key in one string:
//! `https://token-tracker-sync.<name>.workers.dev/<key>`. Both computers use the
//! same address. Each pushes its own hourly rows and pulls everyone's.
//!
//! Wire format (version 1), JSON:
//!   POST <address>/push   { version, machine: {id, name, os}, rows: [UsageRow] }
//!   GET  <address>/pull?since=<server ms>   -> { version, now, rows: [UsageRow], machines: [Machine] }
//!   GET  <address>/ping   -> { ok: true, version }

use crate::settings::{os_name, SYNC_ADDRESS};
use crate::state::AppState;
use crate::store::{now_ms, Machine, Store, UsageRow};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const WIRE_VERSION: u32 = 1;
const PUSHED_UPTO: &str = "sync_pushed_upto";
const PULLED_UPTO: &str = "sync_pulled_upto";
const PUSH_CHUNK: usize = 250;

#[derive(Serialize)]
struct PushBody<'a> {
    version: u32,
    machine: Machine,
    rows: &'a [UsageRow],
}

#[derive(Deserialize)]
struct PullReply {
    now: i64,
    #[serde(default)]
    rows: Vec<UsageRow>,
    #[serde(default)]
    machines: Vec<Machine>,
}

/// Checks the address looks right: https, a host, and a key of at least 24 characters.
pub fn normalize_address(addr: &str) -> Result<String> {
    let a = addr.trim().trim_end_matches('/');
    let rest = a
        .strip_prefix("https://")
        .ok_or_else(|| anyhow!("The sync address starts with https://"))?;
    let (host, key) = rest
        .split_once('/')
        .ok_or_else(|| anyhow!("The sync address ends with a private key after the last /"))?;
    if host.is_empty() || !host.contains('.') {
        bail!("The sync address needs a Worker address, like token-tracker-sync.your-name.workers.dev");
    }
    if key.len() < 24 || key.contains('/') {
        bail!("The private key at the end of the sync address looks too short. Copy the whole address from your other computer.");
    }
    Ok(format!("https://{host}/{key}"))
}

/// The address without its key, for showing on screen.
pub fn host_of(addr: &str) -> String {
    addr.trim_start_matches("https://").split('/').next().unwrap_or("").to_string()
}

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("token-tracker/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
}

fn check(resp: reqwest::blocking::Response) -> Result<reqwest::blocking::Response> {
    let s = resp.status();
    if s == 401 || s == 403 || s == 404 {
        bail!("The sync address was refused. Check it matches the one on your other computer.");
    }
    if !s.is_success() {
        bail!("Sync answered {s}.");
    }
    Ok(resp)
}

pub fn ping(addr: &str) -> Result<()> {
    let resp = client()
        .get(format!("{addr}/ping"))
        .send()
        .map_err(|e| anyhow!("Could not reach the sync address: {e}"))?;
    check(resp)?;
    Ok(())
}

/// One full sync: push what changed here, then pull what changed anywhere.
pub fn run(state: &AppState) -> Result<()> {
    let addr = state
        .secrets
        .lock()
        .unwrap()
        .get(SYNC_ADDRESS)
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Sync is off"))?;
    let (me, my_name) = {
        let s = state.settings.lock().unwrap();
        (s.machine_id.clone(), s.machine_name.clone())
    };
    let http = client();
    let machine = Machine { id: me.clone(), name: my_name, os: os_name().into(), last_seen: now_ms() };

    // Push.
    let (rows, since) = {
        let store = state.store.lock().unwrap();
        let since = store.meta_i64(PUSHED_UPTO).unwrap_or(0);
        (store.rows_to_push(&me, since)?, since)
    };
    let mut pushed_upto = since;
    if rows.is_empty() {
        let resp = http
            .post(format!("{addr}/push"))
            .json(&PushBody { version: WIRE_VERSION, machine: machine.clone(), rows: &[] })
            .send()
            .map_err(|e| anyhow!("Could not reach sync: {e}"))?;
        check(resp)?;
    }
    for chunk in rows.chunks(PUSH_CHUNK) {
        let resp = http
            .post(format!("{addr}/push"))
            .json(&PushBody { version: WIRE_VERSION, machine: machine.clone(), rows: chunk })
            .send()
            .map_err(|e| anyhow!("Could not reach sync: {e}"))?;
        check(resp)?;
        pushed_upto = pushed_upto.max(chunk.iter().map(|r| r.updated).max().unwrap_or(0));
        state.store.lock().unwrap().set_meta(PUSHED_UPTO, &pushed_upto.to_string())?;
    }

    // Pull.
    let since = state.store.lock().unwrap().meta_i64(PULLED_UPTO).unwrap_or(0);
    let resp = http
        .get(format!("{addr}/pull"))
        .query(&[("since", since.to_string())])
        .send()
        .map_err(|e| anyhow!("Could not reach sync: {e}"))?;
    let reply: PullReply = check(resp)?.json().map_err(|e| anyhow!("Could not read sync's answer: {e}"))?;

    let mut store = state.store.lock().unwrap();
    let tx = store.transaction()?;
    let now = now_ms();
    for r in &reply.rows {
        if r.machine == me {
            // Our own rows: only fill gaps (e.g. after "Clear this computer",
            // or for days whose logs Claude Code has since deleted).
            Store::put_row_if_missing(&tx, r, now)?;
        } else {
            Store::put_row(&tx, r, now)?;
        }
    }
    tx.commit()?;
    for m in &reply.machines {
        store.upsert_machine(m)?;
    }
    store.upsert_machine(&machine)?;
    // Overlap by two minutes so nothing written during this pull is missed.
    store.set_meta(PULLED_UPTO, &(reply.now - 120_000).max(0).to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let a = normalize_address(" https://tt.example.workers.dev/abcdefghijklmnopqrstuvwxyz012345/ ").unwrap();
        assert_eq!(a, "https://tt.example.workers.dev/abcdefghijklmnopqrstuvwxyz012345");
        assert_eq!(host_of(&a), "tt.example.workers.dev");
        assert!(normalize_address("http://tt.example.workers.dev/abcdefghijklmnopqrstuvwxyz").is_err());
        assert!(normalize_address("https://tt.example.workers.dev/short").is_err());
        assert!(normalize_address("https://tt.example.workers.dev").is_err());
    }
}
