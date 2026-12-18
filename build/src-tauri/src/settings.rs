//! Settings (settings.json) and secrets (.env), both in the app's own data folder.
//! Secrets never go into settings.json, the database or sync.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub machine_id: String,
    pub machine_name: String,
    pub first_run_done: bool,
    pub plan_name: String,
    pub plan_price_month: f64,
    /// 1 = Monday, 0 = Sunday.
    pub week_start: u8,
    pub start_with_computer: bool,
    pub keep_running_when_closed: bool,
    pub tray_meter: bool,
    /// Provider id -> turned on.
    pub providers_enabled: BTreeMap<String, bool>,
    /// Names given to other computers on this one.
    pub machine_names: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            machine_id: uuid::Uuid::new_v4().to_string(),
            machine_name: default_machine_name().to_string(),
            first_run_done: false,
            plan_name: "Max 20x".into(),
            plan_price_month: 200.0,
            week_start: 1,
            start_with_computer: true,
            keep_running_when_closed: true,
            tray_meter: false,
            providers_enabled: BTreeMap::new(),
            machine_names: BTreeMap::new(),
        }
    }
}

pub fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}

fn default_machine_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows PC"
    } else if cfg!(target_os = "macos") {
        "MacBook"
    } else {
        "Linux PC"
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        let loaded = fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok());
        match loaded {
            Some(s) => s,
            None => {
                let s = Settings::default();
                let _ = s.save(path);
                s
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        write_atomic(path, serde_json::to_string_pretty(self)?.as_bytes())
    }

    pub fn provider_enabled(&self, id: &str) -> bool {
        *self.providers_enabled.get(id).unwrap_or(&true)
    }
}

/// Keys kept in `.env`: one KEY=value per line.
#[derive(Debug, Clone, Default)]
pub struct Secrets {
    values: BTreeMap<String, String>,
    path: PathBuf,
}

pub const ADMIN_KEY: &str = "ANTHROPIC_ADMIN_KEY";
pub const SYNC_ADDRESS: &str = "SYNC_ADDRESS";

impl Secrets {
    pub fn load(path: &Path) -> Secrets {
        let mut values = BTreeMap::new();
        if let Ok(text) = fs::read_to_string(path) {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim().trim_matches('"').to_string();
                    if !v.is_empty() {
                        values.insert(k.trim().to_string(), v);
                    }
                }
            }
        }
        Secrets { values, path: path.to_path_buf() }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(|s| s.as_str())
    }

    pub fn set(&mut self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) if !v.trim().is_empty() => {
                self.values.insert(key.to_string(), v.trim().to_string());
            }
            _ => {
                self.values.remove(key);
            }
        }
        self.save()
    }

    fn save(&self) -> Result<()> {
        let mut out = String::from("# Token Tracker keys. Private to this computer; never synced.\n");
        for (k, v) in &self.values {
            out.push_str(&format!("{k}={v}\n"));
        }
        write_atomic(&self.path, out.as_bytes())?;
        restrict_permissions(&self.path);
        Ok(())
    }

    /// The last four characters, for showing "ends in 4f2a".
    pub fn tail(&self, key: &str) -> Option<String> {
        self.get(key).map(|v| {
            let chars: Vec<char> = v.chars().collect();
            chars[chars.len().saturating_sub(4)..].iter().collect()
        })
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_round_trip_and_tail() {
        let dir = std::env::temp_dir().join(format!("tt-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join(".env");
        let mut s = Secrets::load(&path);
        s.set(ADMIN_KEY, Some("sk-ant-admin01-abcd4f2a")).unwrap();
        let s2 = Secrets::load(&path);
        assert_eq!(s2.get(ADMIN_KEY), Some("sk-ant-admin01-abcd4f2a"));
        assert_eq!(s2.tail(ADMIN_KEY).as_deref(), Some("4f2a"));
        let _ = fs::remove_dir_all(dir);
    }
}
