// Types shared with the Rust side (src-tauri/src/commands.rs and store.rs).

export interface UsageRow {
  machine: string; // computer id, or "account" for an account-wide report
  provider: string;
  source: string; // the tool, e.g. "Claude desktop app" or "API"
  model: string;
  hour: number; // unix seconds, start of the hour (UTC)
  input: number;
  output: number;
  cache_write_5m: number;
  cache_write_1h: number;
  cache_read: number;
  updated: number;
}

export interface Settings {
  machine_id: string;
  machine_name: string;
  first_run_done: boolean;
  plan_name: string;
  plan_price_month: number;
  week_start: number; // 1 Monday, 0 Sunday
  start_with_computer: boolean;
  keep_running_when_closed: boolean;
  tray_meter: boolean;
  providers_enabled: Record<string, boolean>;
  machine_names: Record<string, string>;
}

export interface SourceDef {
  id: string;
  name: string;
  kind: string;
  description: string;
  needs_key: string | null;
}

export interface ProviderInfo {
  id: string;
  name: string;
  monogram: string;
  plan_family: string;
  built: boolean;
  summary: string;
  sources: SourceDef[];
}

export interface ProviderView extends ProviderInfo {
  enabled: boolean;
}

export interface SourceStatus {
  state: "working" | "reading" | "off" | "needs_key" | "error" | "waiting" | string;
  message: string | null;
  error_kind: string | null;
  last_ok: number | null;
  last_try: number | null;
}

export interface LimitReading {
  id: string;
  name: string;
  window_secs: number | null;
  used_pct: number;
  resets_at: number | null;
}

export interface LimitsStatus {
  readings: LimitReading[];
  checked_at: number | null;
}

export interface ModelPrice {
  model: string;
  input: number;
  output: number;
  cache_write: number | null;
  cache_read: number;
}

export interface PriceTable {
  provider: string;
  models: ModelPrice[];
  checked: string;
  edited: boolean;
}

export interface MachineView {
  id: string;
  name: string;
  os: string;
  last_seen: number;
  is_self: boolean;
}

export interface Snapshot {
  version: string;
  os: string;
  settings: Settings;
  keys: { admin_key_tail: string | null; sync_host: string | null };
  providers: ProviderView[];
  planned: ProviderInfo[];
  sources: Record<string, SourceStatus>;
  scan: {
    running: boolean;
    first_done: boolean;
    progress: { files_done: number; files_total: number; new_messages: number };
  };
  sync: {
    configured: boolean;
    running: boolean;
    last_ok: number | null;
    last_try: number | null;
    error: string | null;
    failing_since: number | null;
  };
  limits: Record<string, LimitsStatus>;
  machines: MachineView[];
  prices: PriceTable[];
  earliest_hour: number | null;
  local_earliest_hour: number | null;
  local_tokens: number;
}

export type Screen = "home" | "limits" | "usage" | "cost" | "providers" | "settings";
export type RangeKind = "day" | "week" | "month" | "custom";
