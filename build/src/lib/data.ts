// Turns hourly usage rows into what the screens show: totals, splits, cost
// at API prices, and limit pace. Pure functions, so they are easy to test.

import type { LimitReading, ModelPrice, PriceTable, UsageRow } from "./types.ts";
import { addDays, dayKey, startOfDay } from "./dates.ts";

export interface Kinds {
  input: number;
  output: number;
  cacheWrite: number;
  cacheRead: number;
}

export interface Totals {
  tokens: number;
  cost: number; // dollars, priced models only
  kinds: Kinds;
  costKinds: Kinds; // dollars per kind
  unpricedTokens: number;
}

export const emptyKinds = (): Kinds => ({ input: 0, output: 0, cacheWrite: 0, cacheRead: 0 });
export const emptyTotals = (): Totals => ({ tokens: 0, cost: 0, kinds: emptyKinds(), costKinds: emptyKinds(), unpricedTokens: 0 });

export const rowTokens = (r: UsageRow) => r.input + r.output + r.cache_write_5m + r.cache_write_1h + r.cache_read;

// ---------- prices ----------

export type PriceIndex = Map<string, ModelPrice>;

export const cacheWrite5m = (p: ModelPrice) => p.cache_write ?? p.input * 1.25;
/** The 1-hour cache costs 2 times input: 1.6 times the 5-minute write. */
export const cacheWrite1h = (p: ModelPrice) => cacheWrite5m(p) * 1.6;

export function priceIndex(tables: PriceTable[]): PriceIndex {
  const m: PriceIndex = new Map();
  for (const t of tables) for (const p of t.models) m.set(`${t.provider}|${p.model}`, p);
  return m;
}

export function priceFor(idx: PriceIndex, provider: string, model: string): ModelPrice | undefined {
  return idx.get(`${provider}|${model}`);
}

/** Dollars per kind for one row, or null when the model has no price. */
export function rowCostKinds(r: UsageRow, idx: PriceIndex): Kinds | null {
  const p = priceFor(idx, r.provider, r.model);
  if (!p) return null;
  return {
    input: (r.input * p.input) / 1e6,
    output: (r.output * p.output) / 1e6,
    cacheWrite: (r.cache_write_5m * cacheWrite5m(p) + r.cache_write_1h * cacheWrite1h(p)) / 1e6,
    cacheRead: (r.cache_read * p.cache_read) / 1e6,
  };
}

export function addRow(t: Totals, r: UsageRow, idx: PriceIndex) {
  const n = rowTokens(r);
  t.tokens += n;
  t.kinds.input += r.input;
  t.kinds.output += r.output;
  t.kinds.cacheWrite += r.cache_write_5m + r.cache_write_1h;
  t.kinds.cacheRead += r.cache_read;
  const c = rowCostKinds(r, idx);
  if (c) {
    t.costKinds.input += c.input;
    t.costKinds.output += c.output;
    t.costKinds.cacheWrite += c.cacheWrite;
    t.costKinds.cacheRead += c.cacheRead;
    t.cost += c.input + c.output + c.cacheWrite + c.cacheRead;
  } else {
    t.unpricedTokens += n;
  }
}

export function totals(rows: UsageRow[], idx: PriceIndex): Totals {
  const t = emptyTotals();
  for (const r of rows) addRow(t, r, idx);
  return t;
}

/** Totals grouped by a key, largest first. */
export function groupBy(rows: UsageRow[], idx: PriceIndex, key: (r: UsageRow) => string): { key: string; t: Totals }[] {
  const m = new Map<string, Totals>();
  for (const r of rows) {
    const k = key(r);
    let t = m.get(k);
    if (!t) m.set(k, (t = emptyTotals()));
    addRow(t, r, idx);
  }
  return [...m.entries()].map(([key, t]) => ({ key, t })).sort((a, b) => b.t.tokens - a.t.tokens);
}

/** Models that show up in usage but have no price yet. */
export function unpricedModels(rows: UsageRow[], idx: PriceIndex): { provider: string; model: string; tokens: number; first: number }[] {
  const m = new Map<string, { provider: string; model: string; tokens: number; first: number }>();
  for (const r of rows) {
    if (priceFor(idx, r.provider, r.model)) continue;
    const k = `${r.provider}|${r.model}`;
    const e = m.get(k) ?? { provider: r.provider, model: r.model, tokens: 0, first: r.hour };
    e.tokens += rowTokens(r);
    e.first = Math.min(e.first, r.hour);
    m.set(k, e);
  }
  return [...m.values()].sort((a, b) => b.tokens - a.tokens);
}

// ---------- filters ----------

export interface Filter {
  provider: string; // "all" or a provider id
  computer: string; // "both" or a machine id
}

/** Account-wide rows (API use) count only when every computer is shown. */
export function applyFilter(rows: UsageRow[], f: Filter, enabled: Set<string>): UsageRow[] {
  return rows.filter(
    (r) =>
      enabled.has(r.provider) &&
      (f.provider === "all" || r.provider === f.provider) &&
      (f.computer === "both" || r.machine === f.computer),
  );
}

export function inSpan(rows: UsageRow[], start: Date, end: Date): UsageRow[] {
  const a = start.getTime() / 1000;
  const b = end.getTime() / 1000;
  return rows.filter((r) => r.hour >= a && r.hour < b);
}

// ---------- by day and by hour ----------

export interface Bucket {
  tokens: number;
  cost: number;
}

/** Tokens and cost per local day. */
export function byDay(rows: UsageRow[], idx: PriceIndex): Map<string, Bucket> {
  const m = new Map<string, Bucket>();
  for (const r of rows) {
    const k = dayKey(new Date(r.hour * 1000));
    const b = m.get(k) ?? { tokens: 0, cost: 0 };
    b.tokens += rowTokens(r);
    const c = rowCostKinds(r, idx);
    if (c) b.cost += c.input + c.output + c.cacheWrite + c.cacheRead;
    m.set(k, b);
  }
  return m;
}

/** Tokens and cost for each of the 24 local hours of one day. */
export function byHour(rows: UsageRow[], idx: PriceIndex, day: Date): Bucket[] {
  const out: Bucket[] = Array.from({ length: 24 }, () => ({ tokens: 0, cost: 0 }));
  const start = startOfDay(day).getTime();
  const end = addDays(day, 1).getTime();
  for (const r of rows) {
    const t = r.hour * 1000;
    if (t < start || t >= end) continue;
    const h = new Date(t).getHours();
    out[h].tokens += rowTokens(r);
    const c = rowCostKinds(r, idx);
    if (c) out[h].cost += c.input + c.output + c.cacheWrite + c.cacheRead;
  }
  return out;
}

// ---------- plan comparison ----------

export const DAYS_PER_MONTH = 365 / 12;

/** What the plan costs for a period: the monthly price for a calendar month, else by day. */
export function planCost(monthly: number, kind: string, days: number): number {
  if (kind === "month") return monthly;
  if (kind === "week") return (monthly * 12) / 52;
  return (monthly * 12 * days) / 365;
}

// ---------- limits ----------

export interface Pace {
  leftPct: number;
  usedPct: number;
  /** Share of the time window gone, 0 to 100; null when unknown. */
  elapsedPct: number | null;
  /** Ahead of pace: using faster than the window passes. */
  ahead: boolean;
  /** When it runs out at this rate, if before the reset (ms). */
  runsOutAt: number | null;
}

export function pace(l: LimitReading, now: number): Pace {
  const used = Math.min(100, Math.max(0, l.used_pct));
  let elapsed: number | null = null;
  let runsOutAt: number | null = null;
  if (l.window_secs && l.resets_at) {
    const windowMs = l.window_secs * 1000;
    const resetMs = l.resets_at * 1000;
    const startMs = resetMs - windowMs;
    elapsed = Math.min(100, Math.max(0, ((now - startMs) / windowMs) * 100));
    const gone = now - startMs;
    if (used > 0 && gone > 0 && used < 100) {
      const rate = used / gone; // percent per ms
      const out = now + (100 - used) / rate;
      if (out < resetMs) runsOutAt = out;
    }
  }
  // A little slack so a limit is not flagged for being 1% ahead.
  const ahead = elapsed !== null && used > elapsed + 3 && runsOutAt !== null;
  return { leftPct: 100 - used, usedPct: used, elapsedPct: elapsed, ahead, runsOutAt };
}

/**
 * How much of a weekly limit each day of the current window used. The plan
 * only reports the total, so it is shared out by each day's cost at API prices
 * (a fair stand-in for how the plan counts use).
 */
export function weeklyShareByDay(limit: LimitReading, rows: UsageRow[], idx: PriceIndex, provider: string): { day: Date; pct: number }[] {
  if (!limit.resets_at || !limit.window_secs) return [];
  const end = limit.resets_at * 1000;
  const start = end - limit.window_secs * 1000;
  const mine = rows.filter((r) => r.provider === provider && r.machine !== "account" && r.hour * 1000 >= start && r.hour * 1000 < end);
  const perDay = byDay(mine, idx);
  const firstDay = startOfDay(new Date(start));
  const out: { day: Date; pct: number }[] = [];
  let sum = 0;
  for (let d = firstDay; d.getTime() < end; d = addDays(d, 1)) {
    const b = perDay.get(dayKey(d));
    const v = b ? b.cost || b.tokens / 1e6 : 0;
    sum += v;
    out.push({ day: d, pct: v });
  }
  for (const o of out) o.pct = sum > 0 ? (o.pct / sum) * limit.used_pct : 0;
  return out;
}
