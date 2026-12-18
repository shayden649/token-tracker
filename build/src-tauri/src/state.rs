//! Everything the app holds while running.

use crate::prices::{table_for, PriceTable, SavedPrices};
use crate::providers::{LimitReading, Provider, ScanProgress};
use crate::settings::{Secrets, Settings};
use crate::store::Store;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

pub struct Paths {
    pub db: PathBuf,
    pub settings: PathBuf,
    pub secrets: PathBuf,
    pub prices: PathBuf,
}

/// Work the background worker can be asked to do right away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Job {
    ReadLogs,
    ReadAccount,
    ReadLimits,
    Sync,
    Everything,
}

/// The state of one source, e.g. "claude:logs".
#[derive(Debug, Clone, Serialize, Default)]
pub struct SourceStatus {
    /// "working", "reading", "off", "needs_key", "error" or "waiting".
    pub state: String,
    pub message: Option<String>,
    /// For errors: "KeyRefused", "NeedsSignIn", "NotFound", "Network" or "Other".
    pub error_kind: Option<String>,
    /// Unix ms of the last good read.
    pub last_ok: Option<i64>,
    pub last_try: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ScanStatus {
    pub running: bool,
    pub first_done: bool,
    pub progress: ScanProgress,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SyncStatus {
    pub configured: bool,
    pub running: bool,
    pub last_ok: Option<i64>,
    pub last_try: Option<i64>,
    pub error: Option<String>,
    /// Unix ms when sync started failing; None while it works.
    pub failing_since: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LimitsStatus {
    pub readings: Vec<LimitReading>,
    pub checked_at: Option<i64>,
}

#[derive(Default)]
pub struct Status {
    pub sources: BTreeMap<String, SourceStatus>,
    pub scan: ScanStatus,
    pub sync: SyncStatus,
    pub limits: BTreeMap<String, LimitsStatus>,
}

pub struct AppState {
    pub paths: Paths,
    pub store: Mutex<Store>,
    pub settings: Mutex<Settings>,
    pub secrets: Mutex<Secrets>,
    pub saved_prices: Mutex<SavedPrices>,
    pub status: Mutex<Status>,
    pub providers: Vec<Box<dyn Provider>>,
    pub jobs: Mutex<Option<Sender<Job>>>,
}

impl AppState {
    pub fn send(&self, job: Job) {
        if let Some(tx) = self.jobs.lock().unwrap().as_ref() {
            let _ = tx.send(job);
        }
    }

    pub fn provider(&self, id: &str) -> Option<&dyn Provider> {
        self.providers.iter().find(|p| p.info().id == id).map(|b| b.as_ref())
    }

    pub fn price_tables(&self) -> Vec<PriceTable> {
        let saved = self.saved_prices.lock().unwrap();
        self.providers
            .iter()
            .map(|p| {
                let (defaults, checked) = p.default_prices();
                table_for(p.info().id, defaults, checked, &saved)
            })
            .collect()
    }

    pub fn set_source(&self, key: &str, f: impl FnOnce(&mut SourceStatus)) {
        let mut st = self.status.lock().unwrap();
        f(st.sources.entry(key.to_string()).or_default());
    }

    pub fn machine_id(&self) -> String {
        self.settings.lock().unwrap().machine_id.clone()
    }
}
