//! The provider interface. Every AI provider (Claude today; ChatGPT, Gemini,
//! Grok later) is one module that implements `Provider`. The rest of the app
//! only talks to this trait, so adding a provider changes nothing else.
//!
//! A provider supplies three things:
//!   1. usage: token counts, from files on this computer and/or an account report
//!   2. limits: how much of each plan limit is used and when it resets
//!   3. prices: a default price table, so usage can be costed at API prices

pub mod claude;

use crate::prices::ModelPrice;
use crate::store::Store;
use serde::Serialize;
use std::sync::Mutex;

/// What the app shows about a provider.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// Two letters shown in place of a logo.
    pub monogram: &'static str,
    /// Name of the paid plan, e.g. "Claude Max".
    pub plan_family: &'static str,
    pub built: bool,
    /// One line for the provider list, e.g. "Usage limits and API cost".
    pub summary: &'static str,
    pub sources: Vec<SourceDef>,
}

/// One place the numbers come from.
#[derive(Debug, Clone, Serialize)]
pub struct SourceDef {
    pub id: &'static str,
    pub name: &'static str,
    /// "Usage", "Usage and cost", "Limits" or "Cost".
    pub kind: &'static str,
    pub description: &'static str,
    /// The .env key this source needs, if any.
    pub needs_key: Option<&'static str>,
}

/// One plan limit, as read right now.
#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
pub struct LimitReading {
    pub id: String,
    pub name: String,
    /// "Resets every 5 hours", "Resets Wednesdays at 9:00 am" is worked out in the UI from this.
    pub window_secs: Option<i64>,
    /// 0 to 100.
    pub used_pct: f64,
    /// Unix seconds.
    pub resets_at: Option<i64>,
}

/// Progress while reading local history, shown on first run.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ScanProgress {
    pub files_done: usize,
    pub files_total: usize,
    pub new_messages: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", content = "message")]
pub enum SourceError {
    /// The key was refused by the provider.
    KeyRefused(String),
    /// Needs the user to sign in again in the provider's own app.
    NeedsSignIn(String),
    /// Nothing to read on this computer.
    NotFound(String),
    /// Could not reach the provider.
    Network(String),
    Other(String),
}

impl SourceError {
    pub fn message(&self) -> &str {
        match self {
            SourceError::KeyRefused(m)
            | SourceError::NeedsSignIn(m)
            | SourceError::NotFound(m)
            | SourceError::Network(m)
            | SourceError::Other(m) => m,
        }
    }
}

impl From<anyhow::Error> for SourceError {
    fn from(e: anyhow::Error) -> Self {
        SourceError::Other(e.to_string())
    }
}

pub struct ReadContext<'a> {
    pub machine_id: &'a str,
    pub store: &'a Mutex<Store>,
    pub progress: &'a (dyn Fn(ScanProgress) + Sync),
}

pub trait Provider: Send + Sync {
    fn info(&self) -> ProviderInfo;

    /// Default prices, and the date they were checked against the provider's price page.
    fn default_prices(&self) -> (Vec<ModelPrice>, &'static str);

    /// Reads new usage from files on this computer into the store.
    /// Returns how many new messages were found.
    fn read_local_usage(&self, ctx: &ReadContext) -> Result<usize, SourceError>;

    /// The .env key needed for the account usage report, if the provider has one.
    fn account_key_name(&self) -> Option<&'static str>;

    /// Reads the account usage report into the store (rows for machine "account").
    fn read_account_usage(&self, ctx: &ReadContext, key: &str) -> Result<usize, SourceError>;

    /// Checks a key before it is saved.
    fn check_account_key(&self, key: &str) -> Result<(), SourceError>;

    /// Reads the plan limits right now.
    fn read_limits(&self) -> Result<Vec<LimitReading>, SourceError>;
}

/// Every provider that is built.
pub fn registry() -> Vec<Box<dyn Provider>> {
    vec![Box::new(claude::Claude::new())]
}

/// Providers that are planned but not built yet. They show in Providers and
/// Add provider, and turn into real modules later.
pub fn planned() -> Vec<ProviderInfo> {
    vec![
        ProviderInfo {
            id: "chatgpt",
            name: "ChatGPT",
            monogram: "Ch",
            plan_family: "ChatGPT Plus",
            built: false,
            summary: "Usage limits and API cost",
            sources: vec![
                SourceDef { id: "logs", name: "Codex session logs", kind: "Usage", description: "Token counts from Codex's log folder on this computer.", needs_key: None },
                SourceDef { id: "account", name: "OpenAI usage report", kind: "Usage and cost", description: "API use, read with an admin key from the OpenAI dashboard.", needs_key: Some("OPENAI_ADMIN_KEY") },
                SourceDef { id: "limits", name: "ChatGPT plan limits", kind: "Limits", description: "No official feed, so it reads your account page, like Claude.", needs_key: None },
            ],
        },
        ProviderInfo {
            id: "gemini",
            name: "Gemini and Antigravity",
            monogram: "Ge",
            plan_family: "Google AI",
            built: false,
            summary: "Usage and API cost",
            sources: vec![
                SourceDef { id: "logs", name: "Gemini CLI and Antigravity logs", kind: "Usage", description: "Token counts from their log folders on this computer.", needs_key: None },
                SourceDef { id: "account", name: "Google Cloud billing export", kind: "Usage and cost", description: "API use and what it cost.", needs_key: Some("GOOGLE_API_KEY") },
            ],
        },
        ProviderInfo {
            id: "grok",
            name: "Grok",
            monogram: "Gr",
            plan_family: "SuperGrok",
            built: false,
            summary: "Usage and API cost",
            sources: vec![
                SourceDef { id: "account", name: "xAI usage report", kind: "Usage and cost", description: "API use, read with a management key from the xAI console.", needs_key: Some("XAI_MANAGEMENT_KEY") },
            ],
        },
    ]
}
