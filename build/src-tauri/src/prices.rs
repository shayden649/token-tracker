//! Price tables: dollars per million tokens, one table per provider.
//! Each provider ships default prices; edits are saved in prices.json and
//! override the defaults. Cost is always worked out from these tables.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelPrice {
    /// The model id as it appears in usage, e.g. "claude-opus-5-5".
    pub model: String,
    pub input: f64,
    pub output: f64,
    /// 5-minute cache write. None means 1.25 times input.
    pub cache_write: Option<f64>,
    pub cache_read: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PriceTable {
    pub provider: String,
    pub models: Vec<ModelPrice>,
    /// When the defaults were last checked against the provider's price page.
    pub checked: String,
    /// True when the user has edited this table.
    pub edited: bool,
}

/// Saved edits, keyed by provider id.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SavedPrices {
    pub tables: BTreeMap<String, Vec<ModelPrice>>,
}

impl SavedPrices {
    pub fn load(path: &Path) -> SavedPrices {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

impl ModelPrice {
    pub fn cache_write_5m(&self) -> f64 {
        self.cache_write.unwrap_or(self.input * 1.25)
    }
    /// The 1-hour cache costs 2 times input, which is 1.6 times the 5-minute write.
    pub fn cache_write_1h(&self) -> f64 {
        self.cache_write_5m() * 1.6
    }
    /// Dollars for one usage row.
    pub fn cost(&self, r: &crate::store::UsageRow) -> f64 {
        (r.input as f64 * self.input
            + r.output as f64 * self.output
            + r.cache_write_5m as f64 * self.cache_write_5m()
            + r.cache_write_1h as f64 * self.cache_write_1h()
            + r.cache_read as f64 * self.cache_read)
            / 1_000_000.0
    }
}

/// The table in use for a provider: saved edits if any, otherwise the defaults.
/// Models the defaults know about but the saved table lacks are added, so a new
/// default price shows up without undoing the user's edits.
pub fn table_for(provider: &str, defaults: Vec<ModelPrice>, checked: &str, saved: &SavedPrices) -> PriceTable {
    match saved.tables.get(provider) {
        Some(edited) => {
            let mut models = edited.clone();
            for d in defaults {
                if !models.iter().any(|m| m.model == d.model) {
                    models.push(d);
                }
            }
            PriceTable { provider: provider.into(), models, checked: checked.into(), edited: true }
        }
        None => PriceTable { provider: provider.into(), models: defaults, checked: checked.into(), edited: false },
    }
}
