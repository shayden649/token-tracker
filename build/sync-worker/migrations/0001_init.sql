-- Token Tracker sync, wire format v1.
-- One row per computer, provider, tool, model and UTC hour, as the app stores it.
-- `updated` is the sending computer's clock; `received` is this server's clock,
-- and is what /pull?since= compares against.
CREATE TABLE IF NOT EXISTS usage (
  machine        TEXT    NOT NULL,
  provider       TEXT    NOT NULL,
  source         TEXT    NOT NULL,
  model          TEXT    NOT NULL,
  hour           INTEGER NOT NULL,
  input          INTEGER NOT NULL DEFAULT 0,
  output         INTEGER NOT NULL DEFAULT 0,
  cache_write_5m INTEGER NOT NULL DEFAULT 0,
  cache_write_1h INTEGER NOT NULL DEFAULT 0,
  cache_read     INTEGER NOT NULL DEFAULT 0,
  updated        INTEGER NOT NULL DEFAULT 0,
  received       INTEGER NOT NULL,
  PRIMARY KEY (machine, provider, source, model, hour)
);

CREATE INDEX IF NOT EXISTS usage_received ON usage (received);

CREATE TABLE IF NOT EXISTS machines (
  id        TEXT    PRIMARY KEY,
  name      TEXT    NOT NULL,
  os        TEXT    NOT NULL,
  last_seen INTEGER NOT NULL
);
