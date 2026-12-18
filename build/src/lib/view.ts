// Small pieces of wording and layout shared by the Usage and Cost screens.

import type { Range } from "./dates.ts";
import type { RangeWords } from "./words.ts";
import type { Series } from "./chart.ts";
import { clock } from "./format.ts";

/** "this week" -> "Tokens this week"; "the week of 23 Nov to 29 Nov" -> "Tokens in the week of ...". */
export function titled(prefix: string, w: RangeWords): string {
  return `${prefix} ${phraseIn(w)}`;
}

/** "Thursday was the busiest day.", "2pm was the busiest hour.", "Today is the busiest day so far." */
export function busiest(s: Series, w: RangeWords, what: "busiest" | "cost the most"): string {
  if (!s.peak) return "";
  const unit = s.hourly ? "hour" : "day";
  if (what === "cost the most") return `${s.peak.name} cost the most`;
  if (s.peak.name === "Today") return `Today is the busiest ${unit} so far.`;
  return `${s.peak.name} ${w.current ? "is" : "was"} the busiest ${unit}${w.current ? " so far" : ""}.`;
}

/** "So far, up to 3:20 pm." for today. */
export function soFar(r: Range, now: Date): string {
  if (r.kind !== "day") return "";
  if (now < r.start || now >= r.end) return "";
  return `So far, up to ${clock(now)}.`;
}

/** Spacing for the bar chart: thinner bars when there are more of them. */
export function barStyle(count: number): { gap: number; radius: number } {
  if (count > 20) return { gap: 6, radius: 6 };
  if (count > 14) return { gap: 8, radius: 6 };
  return { gap: 14, radius: 8 };
}

/** "ChatGPT, Gemini or Grok". */
export function orList(names: string[]): string {
  if (names.length <= 1) return names[0] ?? "";
  return `${names.slice(0, -1).join(", ")} or ${names[names.length - 1]}`;
}

/** "this week", "in the week of 23 Nov to 29 Nov", "on Fri 4 Dec 2026". */
export function phraseIn(w: RangeWords): string {
  return w.phrase.startsWith("the ") ? `in ${w.phrase}` : w.phrase;
}

/** "This week's", "Today's", "November's"; null when the range has no short name. */
function possessive(w: RangeWords, kind: string): string | null {
  if (kind === "custom") return null;
  if (kind === "day" && w.name !== "Today" && w.name !== "Yesterday") return null;
  if (kind === "week" && w.name !== "This week" && w.name !== "Last week") return null;
  return `${w.name}'s`;
}

/** "This week's use so far", "November's use", "Use on Fri 4 Dec 2026". */
export function useOf(w: RangeWords, kind: string): string {
  const p = possessive(w, kind);
  const base = p ? `${p} use` : `Use ${phraseIn(w)}`;
  return w.current ? `${base} so far` : base;
}

/** "this week's tokens", "November's tokens", "the tokens on Fri 4 Dec 2026". */
export function tokensOf(w: RangeWords, kind: string): string {
  const p = possessive(w, kind);
  if (!p) return `the tokens ${phraseIn(w)}`;
  return `${/^[A-Z][a-z]+ /.test(p) || p === "Today's" || p === "Yesterday's" ? p.charAt(0).toLowerCase() + p.slice(1) : p} tokens`;
}
