// Date ranges in the computer's local time. Usage is stored by UTC hour;
// every screen groups it into local days and hours here.

import type { RangeKind } from "./types.ts";
import { dayMonth, fullDate, monthLong, weekdayDate } from "./format.ts";

export interface Range {
  kind: RangeKind;
  start: Date; // local midnight, included
  end: Date; // local midnight, not included
}

export const DAY_MS = 86400000;

export function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

export function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
}

export function addMonths(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth() + n, 1);
}

export function startOfWeek(d: Date, weekStart: number): Date {
  const day = startOfDay(d);
  const diff = (day.getDay() - weekStart + 7) % 7;
  return addDays(day, -diff);
}

export function startOfMonth(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), 1);
}

export function sameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

export function dayKey(d: Date): string {
  return `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`;
}

/** Number of calendar days in a range. */
export function dayCount(r: { start: Date; end: Date }): number {
  return Math.round((r.end.getTime() - r.start.getTime()) / DAY_MS);
}

export function days(r: { start: Date; end: Date }): Date[] {
  const out: Date[] = [];
  for (let d = r.start; d < r.end; d = addDays(d, 1)) out.push(d);
  return out;
}

export function rangeFor(kind: RangeKind, anchor: Date, weekStart: number, custom?: { start: Date; end: Date } | null): Range {
  switch (kind) {
    case "day": {
      const s = startOfDay(anchor);
      return { kind, start: s, end: addDays(s, 1) };
    }
    case "week": {
      const s = startOfWeek(anchor, weekStart);
      return { kind, start: s, end: addDays(s, 7) };
    }
    case "month": {
      const s = startOfMonth(anchor);
      return { kind, start: s, end: addMonths(s, 1) };
    }
    case "custom": {
      const c = custom ?? { start: addDays(startOfDay(anchor), -6), end: addDays(startOfDay(anchor), 1) };
      return { kind, start: startOfDay(c.start), end: startOfDay(c.end) };
    }
  }
}

/** The period just before, the same length. */
export function previousRange(r: Range): Range {
  if (r.kind === "month") return { kind: r.kind, start: addMonths(r.start, -1), end: r.start };
  const n = dayCount(r);
  return { kind: r.kind, start: addDays(r.start, -n), end: r.start };
}

/** Moves a range one step back (-1) or forward (+1). */
export function stepAnchor(kind: RangeKind, anchor: Date, dir: number, custom?: { start: Date; end: Date } | null): Date {
  switch (kind) {
    case "day":
      return addDays(anchor, dir);
    case "week":
      return addDays(anchor, 7 * dir);
    case "month":
      return addMonths(anchor, dir);
    case "custom": {
      const n = custom ? dayCount(custom) : 7;
      return addDays(anchor, n * dir);
    }
  }
}

export function containsDay(r: { start: Date; end: Date }, d: Date): boolean {
  const t = startOfDay(d).getTime();
  return t >= r.start.getTime() && t < r.end.getTime();
}

/** "2 Nov to 6 Dec 2026", "28 Dec 2026 to 3 Jan 2027". */
export function spanLabel(start: Date, endExclusive: Date): string {
  const last = addDays(endExclusive, -1);
  if (sameDay(start, last)) return fullDate(start);
  if (start.getFullYear() === last.getFullYear()) return `${dayMonth(start)} to ${fullDate(last)}`;
  return `${fullDate(start)} to ${fullDate(last)}`;
}

export function rangeLabel(r: Range): string {
  switch (r.kind) {
    case "day":
      return weekdayDate(r.start);
    case "month":
      return `${monthLong(r.start)} ${r.start.getFullYear()}`;
    default:
      return spanLabel(r.start, r.end);
  }
}

/** Unix seconds of a local date, for asking the store for hours. */
export const unix = (d: Date) => Math.floor(d.getTime() / 1000);
