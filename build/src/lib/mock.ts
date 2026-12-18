// Sample data for previewing the screens in a plain browser (npm run dev) and
// for tests. The real app never loads this file. Add ?state=firstrun,
// ?state=syncfailed, ?state=synoff or ?state=keyrefused to the address to see
// those states.

import type { ModelPrice, Snapshot, UsageRow } from "./types.ts";

const params = typeof location !== "undefined" ? new URLSearchParams(location.search) : new URLSearchParams();
const mode = params.get("state") ?? "";

const HOUR = 3600;
const now = () => Date.now();
const PC = "pc-0000";
const MAC = "mac-0000";

function rng(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

function p(model: string, input: number, output: number, cache_read: number): ModelPrice {
  return { model, input, output, cache_write: null, cache_read };
}

const defaultPrices: ModelPrice[] = [
  p("claude-fable-5-2", 8, 40, 0.2),
  p("claude-opus-5-5", 4, 20, 0.2),
  p("claude-opus-5-5-fast", 8, 40, 0.4),
  p("claude-opus-5", 5, 25, 0.5),
  p("claude-sonnet-5-5", 2, 10, 0.1),
  p("claude-sonnet-4-6", 3, 15, 0.3),
  p("claude-haiku-5-5", 0.1, 0.5, 0.01),
];

function makeRows(): UsageRow[] {
  const r = rng(7);
  const rows: UsageRow[] = [];
  const endHour = Math.floor(now() / 1000 / HOUR) * HOUR;
  const start = endHour - 75 * 24 * HOUR;
  const models = [
    { id: "claude-sonnet-5-5", share: 0.47 },
    { id: "claude-opus-5-5", share: 0.44 },
    { id: "claude-haiku-5-5", share: 0.09 },
  ];
  for (let h = start; h <= endHour; h += HOUR) {
    const d = new Date(h * 1000);
    const hour = d.getHours();
    const weekend = d.getDay() === 0 || d.getDay() === 6;
    const dayMood = 0.4 + rng(Math.floor(h / 86400))() * 1.2;
    let activity = hour >= 8 && hour <= 22 ? Math.sin(((hour - 8) / 14) * Math.PI) : 0.02;
    if (weekend) activity *= 0.35;
    activity *= dayMood;
    if (r() > 0.85) activity *= 0.2;
    for (const [machine, weight, source] of [
      [PC, 0.64, "Claude desktop app"],
      [MAC, 0.36, "Claude Code CLI"],
    ] as const) {
      if (r() < 0.25) continue;
      for (const m of models) {
        const total = Math.round(activity * weight * m.share * 1_100_000 * (0.6 + r() * 0.8));
        if (total < 2000) continue;
        rows.push({
          machine,
          provider: "claude",
          source: r() > 0.8 ? "VS Code" : source,
          model: m.id,
          hour: h,
          input: Math.round(total * 0.13),
          output: Math.round(total * 0.064),
          cache_write_5m: Math.round(total * 0.05),
          cache_write_1h: Math.round(total * 0.022),
          cache_read: Math.round(total * 0.734),
          updated: now(),
        });
      }
    }
    // A little API use, read from the Console report.
    if (hour === 15 && !weekend) {
      rows.push({
        machine: "account",
        provider: "claude",
        source: "API",
        model: "claude-sonnet-5-5",
        hour: h,
        input: 180_000,
        output: 42_000,
        cache_write_5m: 30_000,
        cache_write_1h: 0,
        cache_read: 260_000,
        updated: now(),
      });
    }
  }
  // A model the price table doesn't know yet.
  rows.push({
    machine: PC,
    provider: "claude",
    source: "Claude Code CLI",
    model: "claude-opus-5-6",
    hour: endHour - 20 * HOUR,
    input: 120_000,
    output: 60_000,
    cache_write_5m: 80_000,
    cache_write_1h: 0,
    cache_read: 940_000,
    updated: now(),
  });
  return rows;
}

let rows: UsageRow[] = mode === "firstrun" ? [] : makeRows();

function nextWeekday(day: number, hour: number): number {
  const d = new Date();
  d.setHours(hour, 0, 0, 0);
  const add = (day - d.getDay() + 7) % 7 || 7;
  d.setDate(d.getDate() + add);
  return Math.floor(d.getTime() / 1000);
}

function limits() {
  return {
    claude: {
      readings: [
        { id: "five_hour", name: "Current session", window_secs: 5 * HOUR, used_pct: 62, resets_at: Math.floor(now() / 1000) + 108 * 60 },
        { id: "seven_day", name: "This week, all models", window_secs: 7 * 24 * HOUR, used_pct: 71, resets_at: nextWeekday(3, 9) },
        { id: "seven_day_opus", name: "This week, Opus only", window_secs: 7 * 24 * HOUR, used_pct: 38, resets_at: nextWeekday(3, 9) },
      ],
      checked_at: now() - 60_000,
    },
  };
}

let address: string | null = mode === "firstrun" || mode === "syncoff" ? null : "https://token-sync.your-name.workers.dev/k3y-of-at-least-24-characters";
let savedPrices: ModelPrice[] | null = null;
let adminKey: string | null = mode === "firstrun" ? null : "sk-ant-admin01-xxxx4f2a";

const snap: Snapshot = {
  version: "1.0.0",
  os: "Windows",
  settings: {
    machine_id: PC,
    machine_name: "Windows PC",
    first_run_done: mode !== "firstrun",
    plan_name: "Max 20x",
    plan_price_month: 200,
    week_start: 1,
    start_with_computer: true,
    keep_running_when_closed: true,
    tray_meter: false,
    providers_enabled: {},
    machine_names: {},
  },
  keys: { admin_key_tail: null, sync_host: null },
  providers: [
    {
      id: "claude",
      name: "Claude",
      monogram: "Cl",
      plan_family: "Claude Max",
      built: true,
      summary: "Usage limits, tokens and API cost",
      enabled: true,
      sources: [
        { id: "logs", name: "Claude Code session logs", kind: "Usage", description: "Token counts from this computer's log folder.", needs_key: null },
        { id: "account", name: "Claude Console usage report", kind: "Usage and cost", description: "API use, read with your admin key.", needs_key: "ANTHROPIC_ADMIN_KEY" },
        { id: "limits", name: "Claude account limits", kind: "Limits", description: "No official feed, so it reads your account's usage page.", needs_key: null },
        { id: "prices", name: "Price table", kind: "Cost", description: "Checked against Anthropic's price page.", needs_key: null },
      ],
    },
  ],
  planned: [
    {
      id: "chatgpt",
      name: "ChatGPT",
      monogram: "Ch",
      plan_family: "ChatGPT Plus",
      built: false,
      summary: "Usage limits and API cost",
      sources: [
        { id: "logs", name: "Codex session logs", kind: "Usage", description: "Token counts from Codex's log folder on this computer.", needs_key: null },
        { id: "account", name: "OpenAI usage report", kind: "Usage and cost", description: "API use, read with an admin key from the OpenAI dashboard.", needs_key: "OPENAI_ADMIN_KEY" },
        { id: "limits", name: "ChatGPT plan limits", kind: "Limits", description: "No official feed, so it reads your account page, like Claude.", needs_key: null },
      ],
    },
    {
      id: "gemini",
      name: "Gemini and Antigravity",
      monogram: "Ge",
      plan_family: "Google AI",
      built: false,
      summary: "Usage and API cost",
      sources: [
        { id: "logs", name: "Gemini CLI and Antigravity logs", kind: "Usage", description: "Token counts from their log folders on this computer.", needs_key: null },
        { id: "account", name: "Google Cloud billing export", kind: "Usage and cost", description: "API use and what it cost.", needs_key: "GOOGLE_API_KEY" },
      ],
    },
    {
      id: "grok",
      name: "Grok",
      monogram: "Gr",
      plan_family: "SuperGrok",
      built: false,
      summary: "Usage and API cost",
      sources: [{ id: "account", name: "xAI usage report", kind: "Usage and cost", description: "API use, read with a management key from the xAI console.", needs_key: "XAI_MANAGEMENT_KEY" }],
    },
  ],
  sources: {},
  scan: { running: false, first_done: true, progress: { files_done: 336, files_total: 336, new_messages: 0 } },
  sync: { configured: false, running: false, last_ok: null, last_try: null, error: null, failing_since: null },
  limits: {},
  machines: [],
  prices: [],
  earliest_hour: null,
  local_earliest_hour: null,
  local_tokens: 0,
};

let scanDone = mode === "firstrun" ? 0 : 336;

function refresh(): Snapshot {
  const t = now();
  const ok = (last = t - 60_000) => ({ state: "working", message: null, error_kind: null, last_ok: last, last_try: last });
  snap.sources = {
    "claude:logs": scanDone < 336 ? { ...ok(), state: "reading" } : ok(),
    "claude:account": adminKey
      ? mode === "keyrefused"
        ? { state: "error", message: "Anthropic refused the admin key. It may have been deleted or rotated.", error_kind: "KeyRefused", last_ok: t - 3 * 86400_000, last_try: t - 60_000 }
        : ok(t - 12 * 60_000)
      : { state: "needs_key", message: null, error_kind: null, last_ok: null, last_try: null },
    "claude:limits": ok(),
    "claude:prices": ok(),
  };
  snap.keys = { admin_key_tail: adminKey ? adminKey.slice(-4) : null, sync_host: address ? new URL(address).host : null };
  snap.scan = { running: scanDone < 336, first_done: scanDone >= 336, progress: { files_done: scanDone, files_total: 336, new_messages: 0 } };
  const failing = mode === "syncfailed";
  snap.sync = address
    ? {
        configured: true,
        running: false,
        last_ok: failing ? t - 40 * 60_000 : t - 2 * 60_000,
        last_try: t - 30_000,
        error: failing ? "The sync Worker did not answer." : null,
        failing_since: failing ? t - 40 * 60_000 : null,
      }
    : { configured: false, running: false, last_ok: null, last_try: null, error: null, failing_since: null };
  snap.limits = mode === "firstrun" && scanDone < 336 ? {} : limits();
  snap.machines = [
    { id: PC, name: snap.settings.machine_name, os: "Windows", last_seen: t, is_self: true },
    ...(address || mode === "syncfailed" ? [{ id: MAC, name: snap.settings.machine_names[MAC] ?? "MacBook", os: "macOS", last_seen: t - 3 * 3600_000, is_self: false }] : []),
  ];
  snap.prices = [{ provider: "claude", models: savedPrices ?? defaultPrices, checked: "3 Nov 2026", edited: !!savedPrices }];
  const hours = rows.map((r) => r.hour);
  snap.earliest_hour = hours.length ? Math.min(...hours) : null;
  const local = rows.filter((r) => r.machine === PC);
  snap.local_earliest_hour = local.length ? Math.min(...local.map((r) => r.hour)) : null;
  snap.local_tokens = local.reduce((a, r) => a + r.input + r.output + r.cache_write_5m + r.cache_write_1h + r.cache_read, 0);
  return structuredClone(snap);
}

const listeners = new Set<() => void>();
function changed() {
  for (const f of listeners) f();
}

export function onMockChanged(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

// The first run reads logs over a few seconds, like the real app.
if (mode === "firstrun") {
  const all = makeRows();
  const timer = setInterval(() => {
    scanDone = Math.min(336, scanDone + 24);
    rows = all.slice(0, Math.floor((all.length * scanDone) / 336));
    changed();
    if (scanDone >= 336) clearInterval(timer);
  }, 700);
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function mockInvoke(cmd: string, args: Record<string, any> = {}): Promise<unknown> {
  await wait(30);
  switch (cmd) {
    case "get_state":
      return refresh();
    case "get_usage":
      return rows.filter((r) => r.hour >= args.fromHour && r.hour < args.toHour);
    case "update_settings":
      Object.assign(snap.settings, Object.fromEntries(Object.entries(args.patch).filter(([, v]) => v !== undefined)));
      changed();
      return refresh();
    case "save_admin_key":
      await wait(600);
      if (!String(args.key).startsWith("sk-ant-admin")) {
        throw "That isn't an admin key. Admin keys start with sk-ant-admin; make one in Claude Console under Settings, then Admin keys.";
      }
      adminKey = args.key;
      changed();
      return refresh();
    case "remove_admin_key":
      adminKey = null;
      changed();
      return refresh();
    case "set_sync_address":
      await wait(600);
      if (!String(args.address).startsWith("https://")) throw "The sync address starts with https://.";
      address = args.address;
      changed();
      return refresh();
    case "remove_sync_address":
      address = null;
      changed();
      return refresh();
    case "get_sync_address":
      return address;
    case "run_job":
      return null;
    case "save_prices":
      savedPrices = args.models;
      changed();
      return refresh();
    case "reset_prices":
      savedPrices = null;
      changed();
      return refresh();
    case "rename_machine":
      if (args.id === PC) snap.settings.machine_name = args.name;
      else snap.settings.machine_names[args.id] = args.name;
      changed();
      return refresh();
    case "set_provider_enabled":
      snap.settings.providers_enabled[args.id] = args.enabled;
      snap.providers = snap.providers.map((p) => (p.id === args.id ? { ...p, enabled: args.enabled } : p));
      changed();
      return refresh();
    case "export_csv":
      return rows.length;
    case "clear_this_computer":
      rows = rows.filter((r) => r.machine !== PC);
      snap.settings.first_run_done = false;
      changed();
      return refresh();
    case "open_url":
      window.open(args.url, "_blank");
      return null;
  }
  throw `Unknown command ${cmd}`;
}
