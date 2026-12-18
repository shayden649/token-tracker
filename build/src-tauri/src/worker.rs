//! The background worker: reads logs every minute, the account report every
//! 30 minutes, limits every 5 minutes, and syncs every 5 minutes. Buttons in the
//! app send it jobs to do one of these right away.

use crate::providers::{ReadContext, ScanProgress, SourceError};
use crate::settings::SYNC_ADDRESS;
use crate::state::{AppState, Job};
use crate::store::{now_ms, LimitSnapshot};
use crate::{sync, tray};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const LOGS_EVERY: Duration = Duration::from_secs(60);
const LIMITS_EVERY: Duration = Duration::from_secs(5 * 60);
const ACCOUNT_EVERY: Duration = Duration::from_secs(30 * 60);
const SYNC_EVERY: Duration = Duration::from_secs(5 * 60);

pub fn start(app: AppHandle) {
    let (tx, rx) = channel::<Job>();
    *app.state::<AppState>().jobs.lock().unwrap() = Some(tx);
    std::thread::spawn(move || {
        let far_past = Instant::now() - Duration::from_secs(24 * 3600);
        let mut last_logs = far_past;
        let mut last_limits = far_past;
        let mut last_account = far_past;
        let mut last_sync = far_past;
        let mut forced: Vec<Job> = vec![Job::Everything];
        loop {
            let force = |j: Job| forced.contains(&j) || forced.contains(&Job::Everything);
            if force(Job::ReadLogs) || last_logs.elapsed() >= LOGS_EVERY {
                read_logs(&app);
                last_logs = Instant::now();
            }
            if force(Job::ReadLimits) || last_limits.elapsed() >= LIMITS_EVERY {
                read_limits(&app);
                last_limits = Instant::now();
            }
            if force(Job::ReadAccount) || last_account.elapsed() >= ACCOUNT_EVERY {
                read_account(&app);
                last_account = Instant::now();
            }
            if force(Job::Sync) || last_sync.elapsed() >= SYNC_EVERY {
                // Read new log lines first, so sync sends the latest numbers.
                if !force(Job::ReadLogs) && force(Job::Sync) {
                    read_logs(&app);
                    last_logs = Instant::now();
                }
                run_sync(&app);
                last_sync = Instant::now();
            }
            forced.clear();
            match rx.recv_timeout(Duration::from_secs(15)) {
                Ok(job) => {
                    forced.push(job);
                    // Gather any other jobs sent at the same moment.
                    while let Ok(j) = rx.try_recv() {
                        forced.push(j);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

fn changed(app: &AppHandle) {
    let _ = app.emit("state-changed", ());
}

fn record_error(state: &AppState, key: &str, e: &SourceError) {
    let kind = serde_json::to_value(e)
        .ok()
        .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(String::from));
    state.set_source(key, |s| {
        s.state = if matches!(e, SourceError::NotFound(_)) { "waiting".into() } else { "error".into() };
        s.message = Some(e.message().to_string());
        s.error_kind = kind;
        s.last_try = Some(now_ms());
    });
}

pub fn read_logs(app: &AppHandle) {
    let state = app.state::<AppState>();
    let machine = state.machine_id();
    let enabled: Vec<String> = {
        let s = state.settings.lock().unwrap();
        state.providers.iter().map(|p| p.info().id.to_string()).filter(|id| s.provider_enabled(id)).collect()
    };
    for p in state.providers.iter() {
        let id = p.info().id;
        let key = format!("{id}:logs");
        if !enabled.iter().any(|e| e == id) {
            state.set_source(&key, |s| {
                s.state = "off".into();
                s.message = None;
            });
            continue;
        }
        {
            let mut st = state.status.lock().unwrap();
            st.scan.running = true;
        }
        state.set_source(&key, |s| s.state = "reading".into());
        changed(app);
        let last_emit = std::sync::Mutex::new(Instant::now());
        let progress = |pr: ScanProgress| {
            let mut st = state.status.lock().unwrap();
            st.scan.progress = pr;
            drop(st);
            let mut le = last_emit.lock().unwrap();
            if le.elapsed() > Duration::from_millis(250) {
                *le = Instant::now();
                changed(app);
            }
        };
        let ctx = ReadContext { machine_id: &machine, store: &state.store, progress: &progress };
        match p.read_local_usage(&ctx) {
            Ok(_) => state.set_source(&key, |s| {
                s.state = "working".into();
                s.message = None;
                s.error_kind = None;
                s.last_ok = Some(now_ms());
                s.last_try = s.last_ok;
            }),
            Err(e) => record_error(&state, &key, &e),
        }
    }
    {
        let mut st = state.status.lock().unwrap();
        st.scan.running = false;
        st.scan.first_done = true;
    }
    changed(app);
}

pub fn read_account(app: &AppHandle) {
    let state = app.state::<AppState>();
    let machine = state.machine_id();
    for p in state.providers.iter() {
        let id = p.info().id;
        let key = format!("{id}:account");
        let Some(key_name) = p.account_key_name() else { continue };
        let enabled = state.settings.lock().unwrap().provider_enabled(id);
        let secret = state.secrets.lock().unwrap().get(key_name).map(String::from);
        let Some(secret) = secret.filter(|_| enabled) else {
            state.set_source(&key, |s| {
                s.state = if enabled { "needs_key".into() } else { "off".into() };
                s.message = None;
                s.error_kind = None;
            });
            continue;
        };
        state.set_source(&key, |s| s.state = "reading".into());
        changed(app);
        let noop = |_: ScanProgress| {};
        let ctx = ReadContext { machine_id: &machine, store: &state.store, progress: &noop };
        match p.read_account_usage(&ctx, &secret) {
            Ok(_) => state.set_source(&key, |s| {
                s.state = "working".into();
                s.message = None;
                s.error_kind = None;
                s.last_ok = Some(now_ms());
                s.last_try = s.last_ok;
            }),
            Err(e) => record_error(&state, &key, &e),
        }
    }
    changed(app);
}

pub fn read_limits(app: &AppHandle) {
    let state = app.state::<AppState>();
    for p in state.providers.iter() {
        let id = p.info().id;
        let key = format!("{id}:limits");
        if !state.settings.lock().unwrap().provider_enabled(id) {
            state.set_source(&key, |s| s.state = "off".into());
            continue;
        }
        match p.read_limits() {
            Ok(readings) => {
                let now = now_ms();
                {
                    let store = state.store.lock().unwrap();
                    for r in &readings {
                        let _ = store.add_limit_snapshot(&LimitSnapshot {
                            provider: id.into(),
                            limit_id: r.id.clone(),
                            at: now / 1000,
                            used_pct: r.used_pct,
                            resets_at: r.resets_at,
                        });
                    }
                }
                {
                    let mut st = state.status.lock().unwrap();
                    let l = st.limits.entry(id.into()).or_default();
                    l.readings = readings;
                    l.checked_at = Some(now);
                }
                state.set_source(&key, |s| {
                    s.state = "working".into();
                    s.message = None;
                    s.error_kind = None;
                    s.last_ok = Some(now);
                    s.last_try = Some(now);
                });
            }
            Err(e) => record_error(&state, &key, &e),
        }
    }
    tray::refresh(app);
    changed(app);
}

pub fn run_sync(app: &AppHandle) {
    let state = app.state::<AppState>();
    let configured = state.secrets.lock().unwrap().get(SYNC_ADDRESS).is_some();
    {
        let mut st = state.status.lock().unwrap();
        st.sync.configured = configured;
        if !configured {
            st.sync.error = None;
            st.sync.failing_since = None;
            return;
        }
        st.sync.running = true;
    }
    changed(app);
    let result = sync::run(&state);
    {
        let now = now_ms();
        let mut st = state.status.lock().unwrap();
        st.sync.running = false;
        st.sync.last_try = Some(now);
        match result {
            Ok(()) => {
                st.sync.last_ok = Some(now);
                st.sync.error = None;
                st.sync.failing_since = None;
            }
            Err(e) => {
                st.sync.error = Some(e.to_string());
                if st.sync.failing_since.is_none() {
                    st.sync.failing_since = Some(st.sync.last_ok.unwrap_or(now));
                }
            }
        }
    }
    changed(app);
}
