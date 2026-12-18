//! The local database: hourly token totals for every computer and provider,
//! plus bookkeeping for reading logs incrementally and for sync.
//!
//! One row = one hour (UTC) of one model, from one source, on one computer.
//! This is also the row format sent to and from the sync Worker.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UsageRow {
    pub machine: String,
    pub provider: String,
    pub source: String,
    pub model: String,
    /// Start of the hour, unix seconds, UTC.
    pub hour: i64,
    pub input: i64,
    pub output: i64,
    pub cache_write_5m: i64,
    pub cache_write_1h: i64,
    pub cache_read: i64,
    /// When this row last changed, unix milliseconds.
    #[serde(default)]
    pub updated: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tokens {
    pub input: i64,
    pub output: i64,
    pub cache_write_5m: i64,
    pub cache_write_1h: i64,
    pub cache_read: i64,
}

impl Tokens {
    pub fn add(&mut self, other: &Tokens) {
        self.input += other.input;
        self.output += other.output;
        self.cache_write_5m += other.cache_write_5m;
        self.cache_write_1h += other.cache_write_1h;
        self.cache_read += other.cache_read;
    }
    pub fn total(&self) -> i64 {
        self.input + self.output + self.cache_write_5m + self.cache_write_1h + self.cache_read
    }
}

/// Key of a usage row (without the numbers).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RowKey {
    pub machine: String,
    pub provider: String,
    pub source: String,
    pub model: String,
    pub hour: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub os: String,
    pub last_seen: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitSnapshot {
    pub provider: String,
    pub limit_id: String,
    pub at: i64,
    pub used_pct: f64,
    pub resets_at: Option<i64>,
}

pub struct FileState {
    pub offset: i64,
}

pub struct Store {
    conn: Connection,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS usage (
  machine TEXT NOT NULL,
  provider TEXT NOT NULL,
  source TEXT NOT NULL,
  model TEXT NOT NULL,
  hour INTEGER NOT NULL,
  input INTEGER NOT NULL DEFAULT 0,
  output INTEGER NOT NULL DEFAULT 0,
  cache_write_5m INTEGER NOT NULL DEFAULT 0,
  cache_write_1h INTEGER NOT NULL DEFAULT 0,
  cache_read INTEGER NOT NULL DEFAULT 0,
  updated INTEGER NOT NULL,
  PRIMARY KEY (machine, provider, source, model, hour)
);
CREATE INDEX IF NOT EXISTS usage_hour ON usage(hour);
CREATE INDEX IF NOT EXISTS usage_updated ON usage(updated);
CREATE TABLE IF NOT EXISTS seen (key TEXT PRIMARY KEY) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS files (
  path TEXT PRIMARY KEY,
  size INTEGER NOT NULL,
  offset INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS machines (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  os TEXT NOT NULL,
  last_seen INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS limit_snapshots (
  provider TEXT NOT NULL,
  limit_id TEXT NOT NULL,
  at INTEGER NOT NULL,
  used_pct REAL NOT NULL,
  resets_at INTEGER,
  PRIMARY KEY (provider, limit_id, at)
);
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
"#;

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }

    pub fn transaction(&mut self) -> Result<Transaction<'_>> {
        Ok(self.conn.transaction()?)
    }

    // ---------- usage ----------

    /// Adds tokens to a row (creating it if needed). Used when reading local logs.
    pub fn add_tokens(tx: &Transaction, key: &RowKey, t: &Tokens, updated: i64) -> Result<()> {
        tx.execute(
            "INSERT INTO usage (machine, provider, source, model, hour, input, output, cache_write_5m, cache_write_1h, cache_read, updated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (machine, provider, source, model, hour) DO UPDATE SET
               input = input + excluded.input,
               output = output + excluded.output,
               cache_write_5m = cache_write_5m + excluded.cache_write_5m,
               cache_write_1h = cache_write_1h + excluded.cache_write_1h,
               cache_read = cache_read + excluded.cache_read,
               updated = excluded.updated",
            params![
                key.machine, key.provider, key.source, key.model, key.hour,
                t.input, t.output, t.cache_write_5m, t.cache_write_1h, t.cache_read, updated
            ],
        )?;
        Ok(())
    }

    /// Replaces a row with exact values. Used for account reports and for rows
    /// pulled from the sync Worker. Only touches `updated` when the numbers change,
    /// so unchanged rows are not pushed again.
    pub fn put_row(tx: &Transaction, r: &UsageRow, updated: i64) -> Result<bool> {
        let changed = tx.execute(
            "INSERT INTO usage (machine, provider, source, model, hour, input, output, cache_write_5m, cache_write_1h, cache_read, updated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (machine, provider, source, model, hour) DO UPDATE SET
               input = excluded.input,
               output = excluded.output,
               cache_write_5m = excluded.cache_write_5m,
               cache_write_1h = excluded.cache_write_1h,
               cache_read = excluded.cache_read,
               updated = excluded.updated
             WHERE input != excluded.input OR output != excluded.output
               OR cache_write_5m != excluded.cache_write_5m OR cache_write_1h != excluded.cache_write_1h
               OR cache_read != excluded.cache_read",
            params![
                r.machine, r.provider, r.source, r.model, r.hour,
                r.input, r.output, r.cache_write_5m, r.cache_write_1h, r.cache_read, updated
            ],
        )?;
        Ok(changed > 0)
    }

    /// Inserts a row only if this computer has no row for that key yet.
    pub fn put_row_if_missing(tx: &Transaction, r: &UsageRow, updated: i64) -> Result<bool> {
        let changed = tx.execute(
            "INSERT OR IGNORE INTO usage (machine, provider, source, model, hour, input, output, cache_write_5m, cache_write_1h, cache_read, updated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                r.machine, r.provider, r.source, r.model, r.hour,
                r.input, r.output, r.cache_write_5m, r.cache_write_1h, r.cache_read, updated
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn usage_between(&self, from_hour: i64, to_hour: i64) -> Result<Vec<UsageRow>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT machine, provider, source, model, hour, input, output, cache_write_5m, cache_write_1h, cache_read, updated
             FROM usage WHERE hour >= ?1 AND hour < ?2 ORDER BY hour",
        )?;
        let rows = stmt
            .query_map(params![from_hour, to_hour], row_from_sql)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn all_usage(&self) -> Result<Vec<UsageRow>> {
        self.usage_between(i64::MIN, i64::MAX)
    }

    /// Rows this computer should push: its own rows and account-report rows changed since `since`.
    pub fn rows_to_push(&self, machine: &str, since: i64) -> Result<Vec<UsageRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT machine, provider, source, model, hour, input, output, cache_write_5m, cache_write_1h, cache_read, updated
             FROM usage WHERE (machine = ?1 OR machine = 'account') AND updated >= ?2 ORDER BY updated",
        )?;
        let rows = stmt
            .query_map(params![machine, since], row_from_sql)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn earliest_hour(&self, machine: Option<&str>) -> Result<Option<i64>> {
        let v: Option<i64> = match machine {
            Some(m) => self.conn.query_row("SELECT MIN(hour) FROM usage WHERE machine = ?1", [m], |r| r.get(0))?,
            None => self.conn.query_row("SELECT MIN(hour) FROM usage", [], |r| r.get(0))?,
        };
        Ok(v)
    }

    pub fn total_tokens(&self, machine: &str) -> Result<i64> {
        let v: Option<i64> = self.conn.query_row(
            "SELECT SUM(input + output + cache_write_5m + cache_write_1h + cache_read) FROM usage WHERE machine = ?1",
            [machine],
            |r| r.get(0),
        )?;
        Ok(v.unwrap_or(0))
    }

    // ---------- log reading bookkeeping ----------

    pub fn mark_seen(tx: &Transaction, key: &str) -> Result<bool> {
        Ok(tx.execute("INSERT OR IGNORE INTO seen (key) VALUES (?1)", [key])? > 0)
    }

    pub fn file_state(&self, path: &str) -> Result<Option<FileState>> {
        Ok(self
            .conn
            .query_row("SELECT offset FROM files WHERE path = ?1", [path], |r| {
                Ok(FileState { offset: r.get(0)? })
            })
            .optional()?)
    }

    pub fn set_file_state(tx: &Transaction, path: &str, size: i64, offset: i64) -> Result<()> {
        tx.execute(
            "INSERT INTO files (path, size, offset) VALUES (?1, ?2, ?3)
             ON CONFLICT (path) DO UPDATE SET size = excluded.size, offset = excluded.offset",
            params![path, size, offset],
        )?;
        Ok(())
    }


    // ---------- machines ----------

    pub fn upsert_machine(&self, m: &Machine) -> Result<()> {
        self.conn.execute(
            "INSERT INTO machines (id, name, os, last_seen) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, os = excluded.os,
               last_seen = MAX(last_seen, excluded.last_seen)",
            params![m.id, m.name, m.os, m.last_seen],
        )?;
        Ok(())
    }

    pub fn machines(&self) -> Result<Vec<Machine>> {
        let mut stmt = self.conn.prepare("SELECT id, name, os, last_seen FROM machines ORDER BY name")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Machine { id: r.get(0)?, name: r.get(1)?, os: r.get(2)?, last_seen: r.get(3)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    // ---------- limits ----------

    pub fn add_limit_snapshot(&self, s: &LimitSnapshot) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO limit_snapshots (provider, limit_id, at, used_pct, resets_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![s.provider, s.limit_id, s.at, s.used_pct, s.resets_at],
        )?;
        // Keep about two months of snapshots.
        self.conn.execute(
            "DELETE FROM limit_snapshots WHERE at < ?1",
            [s.at - 60 * 24 * 3600],
        )?;
        Ok(())
    }


    // ---------- meta ----------

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn meta_i64(&self, key: &str) -> Option<i64> {
        self.meta(key).ok().flatten().and_then(|v| v.parse().ok())
    }

    /// Removes this computer's copy of everything. Logs are read again from scratch,
    /// and the other computer's rows are pulled again from sync.
    pub fn clear_all(&mut self) -> Result<()> {
        self.conn.execute_batch(
            "DELETE FROM usage; DELETE FROM seen; DELETE FROM files; DELETE FROM machines;
             DELETE FROM limit_snapshots; DELETE FROM meta; VACUUM;",
        )?;
        Ok(())
    }
}

fn row_from_sql(r: &rusqlite::Row) -> rusqlite::Result<UsageRow> {
    Ok(UsageRow {
        machine: r.get(0)?,
        provider: r.get(1)?,
        source: r.get(2)?,
        model: r.get(3)?,
        hour: r.get(4)?,
        input: r.get(5)?,
        output: r.get(6)?,
        cache_write_5m: r.get(7)?,
        cache_write_1h: r.get(8)?,
        cache_read: r.get(9)?,
        updated: r.get(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(hour: i64) -> RowKey {
        RowKey { machine: "m1".into(), provider: "claude".into(), source: "Claude Code".into(), model: "claude-opus-5-5".into(), hour }
    }

    #[test]
    fn adding_tokens_accumulates() {
        let mut s = Store::open_in_memory().unwrap();
        let t = Tokens { input: 10, output: 5, cache_write_5m: 1, cache_write_1h: 2, cache_read: 100 };
        let tx = s.transaction().unwrap();
        Store::add_tokens(&tx, &key(3600), &t, 1).unwrap();
        Store::add_tokens(&tx, &key(3600), &t, 2).unwrap();
        tx.commit().unwrap();
        let rows = s.all_usage().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].input, 20);
        assert_eq!(rows[0].cache_read, 200);
        assert_eq!(rows[0].updated, 2);
    }

    #[test]
    fn put_row_only_changes_updated_when_numbers_change() {
        let mut s = Store::open_in_memory().unwrap();
        let row = UsageRow {
            machine: "account".into(), provider: "claude".into(), source: "API".into(), model: "claude-opus-5-5".into(),
            hour: 0, input: 1, output: 2, cache_write_5m: 0, cache_write_1h: 0, cache_read: 0, updated: 0,
        };
        let tx = s.transaction().unwrap();
        assert!(Store::put_row(&tx, &row, 10).unwrap());
        assert!(!Store::put_row(&tx, &row, 20).unwrap());
        tx.commit().unwrap();
        assert_eq!(s.all_usage().unwrap()[0].updated, 10);
    }

    #[test]
    fn seen_keys_dedupe() {
        let mut s = Store::open_in_memory().unwrap();
        let tx = s.transaction().unwrap();
        assert!(Store::mark_seen(&tx, "a").unwrap());
        assert!(!Store::mark_seen(&tx, "a").unwrap());
        tx.commit().unwrap();
    }
}
