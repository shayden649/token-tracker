// Builds the bars for a range: 24 hours for a day, one bar per day otherwise.

import type { Bar } from "../components/Bars.svelte";
import type { Range } from "./dates.ts";
import { addDays, dayKey, days, sameDay, startOfDay } from "./dates.ts";
import { byDay, byHour, type PriceIndex } from "./data.ts";
import { dayLong, dayShort, hourLabel } from "./format.ts";
import type { UsageRow } from "./types.ts";

export interface Series {
  bars: Bar[];
  /** The busiest bar, e.g. "Thursday" or "2pm". */
  peak: { name: string; value: number } | null;
  hourly: boolean;
}

export interface SeriesOptions {
  metric: "tokens" | "cost";
  format: (n: number) => string;
  now: Date;
  /** "dayDate" gives "Mon 30", "day" gives "Mon". */
  weekLabels?: "dayDate" | "day";
  /** Also label the current hour's bar. */
  labelNow?: boolean;
}

export function series(range: Range, rows: UsageRow[], idx: PriceIndex, o: SeriesOptions): Series {
  const today = startOfDay(o.now);
  const pick = (b: { tokens: number; cost: number }) => (o.metric === "cost" ? b.cost : b.tokens);

  if (range.kind === "day") {
    const hours = byHour(rows, idx, range.start).map(pick);
    const isToday = sameDay(range.start, today);
    const nowHour = o.now.getHours();
    const future = (h: number) => range.start > today || (isToday && h > nowHour);
    let peakH = -1;
    hours.forEach((v, h) => {
      if (v > 0 && (peakH < 0 || v > hours[peakH])) peakH = h;
    });
    const bars: Bar[] = hours.map((v, h) => {
      const isNow = isToday && h === nowHour;
      const nearNow = isToday && Math.abs(h - nowHour) === 1;
      let label = "";
      if (isNow) label = "Now";
      else if (h % 3 === 0 && !nearNow) label = hourLabel(h);
      return {
        key: String(h),
        value: v,
        label,
        strong: isNow,
        ring: isNow,
        future: future(h),
        top: v > 0 && (h === peakH || (isNow && o.labelNow)) ? o.format(v) : null,
      };
    });
    return { bars, peak: peakH >= 0 ? { name: hourLabel(peakH), value: hours[peakH] } : null, hourly: true };
  }

  const list = days(range);
  const per = byDay(rows, idx);
  const values = list.map((d) => {
    const b = per.get(dayKey(d));
    return b ? pick(b) : 0;
  });
  let peakI = -1;
  values.forEach((v, i) => {
    if (v > 0 && (peakI < 0 || v > values[peakI])) peakI = i;
  });
  const short = list.length <= 14;
  const weekStartDay = list.length ? (range.kind === "month" ? null : list[0].getDay()) : null;

  const bars: Bar[] = list.map((d, i) => {
    const isToday = sameDay(d, today);
    let label = "";
    if (short) {
      label = isToday ? "Today" : o.weekLabels === "day" ? dayShort(d) : `${dayShort(d)} ${d.getDate()}`;
    } else {
      const firstOfWeek = weekStartDay === null ? d.getDay() === 1 : d.getDay() === weekStartDay;
      const last = i === list.length - 1;
      if (firstOfWeek && i < list.length - 2) label = `${dayShort(d)} ${d.getDate()}`;
      else if (last) label = String(d.getDate());
    }
    return {
      key: dayKey(d),
      value: values[i],
      label,
      strong: isToday && short,
      ring: isToday,
      future: d > today,
      top: values[i] > 0 && (short || i === peakI) ? o.format(values[i]) : null,
    };
  });
  const peakDay = peakI >= 0 ? list[peakI] : null;
  const peakName = peakDay ? (short ? dayLong(peakDay) : `${dayLong(peakDay)} ${peakDay.getDate()}`) : "";
  return { bars, peak: peakDay ? { name: sameDay(peakDay, today) ? "Today" : peakName, value: values[peakI] } : null, hourly: false };
}

/** "7% more than the week before", "4% less than October", "about the same as yesterday". */
export function compare(now: number, before: number, prevName: string): string {
  if (before <= 0) return now > 0 ? `Nothing to compare with ${prevName}` : "";
  const change = ((now - before) / before) * 100;
  if (Math.abs(change) < 1) return `About the same as ${prevName}`;
  return `${Math.round(Math.abs(change))}% ${change > 0 ? "more" : "less"} than ${prevName}`;
}

export function lastDay(range: Range): Date {
  return addDays(range.end, -1);
}
