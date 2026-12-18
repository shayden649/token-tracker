// Words for plan limits: when they reset, whether use is ahead of pace.

import type { LimitReading } from "./types.ts";
import type { Pace } from "./data.ts";
import { addDays, sameDay, startOfDay } from "./dates.ts";
import { clock, dayLong, dayShort, duration, monthShort } from "./format.ts";

const H = 3600;

/** "11:40 pm" today, "tomorrow at 9:00 am", "Wed 9 Dec at 9:00 am". */
export function when(ms: number, now: number): string {
  const d = new Date(ms);
  const today = startOfDay(new Date(now));
  if (sameDay(d, today)) return clock(d);
  if (sameDay(d, addDays(today, 1))) return `tomorrow at ${clock(d)}`;
  return `${dayShort(d)} ${d.getDate()} ${monthShort(d)} at ${clock(d)}`;
}

/** "Back to full at 11:40 pm, in 1 h 48 min", "Back to full Wed 9 Dec at 9:00 am". */
export function backToFull(l: LimitReading, now: number): string {
  if (!l.resets_at) return "No reset time given";
  const ms = l.resets_at * 1000;
  if (l.used_pct <= 0) return "Full";
  const w = when(ms, now);
  const soon = ms - now < 24 * H * 1000;
  return soon ? `Back to full at ${w}, in ${duration(ms - now)}` : `Back to full ${w}`;
}

/** "Resets every 5 hours", "Resets Wednesdays at 9:00 am". */
export function resetsEvery(l: LimitReading): string {
  if (!l.window_secs) return "";
  if (l.window_secs < 24 * H) {
    const h = Math.round(l.window_secs / H);
    return `Resets every ${h} ${h === 1 ? "hour" : "hours"}`;
  }
  if (l.resets_at && Math.round(l.window_secs / H) === 168) {
    const d = new Date(l.resets_at * 1000);
    return `Resets ${dayLong(d)}s at ${clock(d)}`;
  }
  return `Resets every ${Math.round(l.window_secs / 86400)} days`;
}

export function windowWord(l: LimitReading): string {
  if (!l.window_secs) return "window";
  if (l.window_secs < 24 * H) return "session";
  if (Math.round(l.window_secs / H) === 168) return "week";
  return "window";
}

export function paceWord(p: Pace): string {
  if (p.usedPct >= 100) return "Used up.";
  if (p.ahead) return "A little ahead of pace.";
  if (p.elapsedPct !== null && p.usedPct < p.elapsedPct - 15) return "Plenty left.";
  return "On pace.";
}

/** "this evening", "tomorrow morning", "Tuesday evening". */
export function partOfDay(ms: number, now: number): string {
  const d = new Date(ms);
  const h = d.getHours();
  const part = h < 5 ? "night" : h < 12 ? "morning" : h < 17 ? "afternoon" : h < 21 ? "evening" : "night";
  const today = startOfDay(new Date(now));
  if (sameDay(d, today)) return part === "night" && h >= 21 ? "tonight" : `this ${part}`;
  if (sameDay(d, addDays(today, 1))) return `tomorrow ${part}`;
  return `${dayLong(d)} ${part}`;
}

/** "Wednesday at 9:00 am", "11:40 pm". */
export function resetPhrase(ms: number, now: number): string {
  const d = new Date(ms);
  if (sameDay(d, new Date(now))) return `at ${clock(d)}`;
  return `${dayLong(d)} at ${clock(d)}`;
}

/** Limits that share a window, e.g. two weekly limits. */
export function isWeekly(l: LimitReading): boolean {
  return !!l.window_secs && l.window_secs >= 6 * 24 * H;
}
