//! The Claude provider: Claude Code logs for usage, the Claude Console usage
//! report for API use, and the Claude account usage page for plan limits.

pub mod console;
pub mod limits;
pub mod logs;

use super::{LimitReading, Provider, ProviderInfo, ReadContext, SourceDef, SourceError};
use crate::prices::ModelPrice;
use crate::settings::ADMIN_KEY;

pub struct Claude;

impl Claude {
    pub fn new() -> Self {
        Claude
    }
}

fn p(model: &str, input: f64, output: f64, cache_read: f64) -> ModelPrice {
    ModelPrice { model: model.into(), input, output, cache_write: None, cache_read }
}

impl Provider for Claude {
    fn info(&self) -> ProviderInfo {
        ProviderInfo {
            id: "claude",
            name: "Claude",
            monogram: "Cl",
            plan_family: "Claude Max",
            built: true,
            summary: "Usage limits, tokens and API cost",
            sources: vec![
                SourceDef {
                    id: "logs",
                    name: "Claude Code session logs",
                    kind: "Usage",
                    description: "Token counts from this computer's log folder.",
                    needs_key: None,
                },
                SourceDef {
                    id: "account",
                    name: "Claude Console usage report",
                    kind: "Usage and cost",
                    description: "API use, read with your admin key.",
                    needs_key: Some(ADMIN_KEY),
                },
                SourceDef {
                    id: "limits",
                    name: "Claude account limits",
                    kind: "Limits",
                    description: "No official feed, so it reads your account's usage page.",
                    needs_key: None,
                },
                SourceDef {
                    id: "prices",
                    name: "Price table",
                    kind: "Cost",
                    description: "Checked against Anthropic's price page.",
                    needs_key: None,
                },
            ],
        }
    }

    /// Anthropic's API prices in dollars per million tokens. Cache write (5-minute)
    /// is 1.25 times input unless set; the 1-hour cache costs 2 times input.
    fn default_prices(&self) -> (Vec<ModelPrice>, &'static str) {
        (
            vec![
                p("claude-fable-5-2", 8.0, 40.0, 0.20),
                p("claude-fable-5-2-fast", 16.0, 80.0, 0.40),
                p("claude-fable-5-1", 10.0, 50.0, 0.25),
                p("claude-fable-5", 10.0, 50.0, 1.00),
                p("claude-opus-5-5", 4.0, 20.0, 0.20),
                p("claude-opus-5-5-fast", 8.0, 40.0, 0.40),
                p("claude-opus-5", 5.0, 25.0, 0.50),
                p("claude-opus-4-8", 5.0, 25.0, 0.50),
                p("claude-opus-4-7", 5.0, 25.0, 0.50),
                p("claude-opus-4-6", 5.0, 25.0, 0.50),
                p("claude-opus-4-5", 5.0, 25.0, 0.50),
                p("claude-sonnet-5-5", 2.0, 10.0, 0.10),
                p("claude-sonnet-5", 2.0, 10.0, 0.20),
                p("claude-sonnet-4-6", 3.0, 15.0, 0.30),
                p("claude-sonnet-4-5", 3.0, 15.0, 0.30),
                p("claude-haiku-5-5", 0.10, 0.50, 0.01),
                p("claude-haiku-4-5", 1.0, 5.0, 0.10),
            ],
            "3 Nov 2026",
        )
    }

    fn read_local_usage(&self, ctx: &ReadContext) -> Result<usize, SourceError> {
        logs::read_new(ctx)
    }

    fn account_key_name(&self) -> Option<&'static str> {
        Some(ADMIN_KEY)
    }

    fn read_account_usage(&self, ctx: &ReadContext, key: &str) -> Result<usize, SourceError> {
        console::read(ctx, key)
    }

    fn check_account_key(&self, key: &str) -> Result<(), SourceError> {
        if !key.starts_with("sk-ant-admin") {
            return Err(SourceError::KeyRefused(
                "That isn't an admin key. Admin keys start with sk-ant-admin; make one in Claude Console under Settings, then Admin keys.".into(),
            ));
        }
        console::check_key(key)
    }

    fn read_limits(&self) -> Result<Vec<LimitReading>, SourceError> {
        limits::read()
    }
}
