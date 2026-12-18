// How a range is named in sentences: "this week", "today", "in November".

import { addDays, dayCount, sameDay, startOfWeek, type Range } from "./dates.ts";
import { dayMonth, monthLong, weekdayDate } from "./format.ts";

export interface RangeWords {
  /** "this week", "today", "in November", "on Fri 4 Dec", "the week of 23 Nov", "these 21 days". */
  phrase: string;
  /** "This week", "Today", "November", "Fri 4 Dec", "Week of 23 Nov to 29 Nov", "16 Nov to 6 Dec". */
  name: string;
  /** "the week before", "yesterday", "October", "the 21 days before". */
  before: string;
  /** "a week", "a day", "a month", "21 days". */
  period: string;
  /** Whether the range includes today, so totals are "so far". */
  current: boolean;
}

export function rangeWords(r: Range, today: Date, weekStart: number): RangeWords {
  const current = r.start <= today && today < r.end;
  const n = dayCount(r);
  switch (r.kind) {
    case "day": {
      const isToday = sameDay(r.start, today);
      const isYesterday = sameDay(r.start, addDays(today, -1));
      return {
        phrase: isToday ? "today" : isYesterday ? "yesterday" : `on ${weekdayDate(r.start)}`,
        name: isToday ? "Today" : isYesterday ? "Yesterday" : weekdayDate(r.start),
        before: isToday ? "yesterday" : "the day before",
        period: "a day",
        current,
      };
    }
    case "week": {
      const thisWeek = sameDay(r.start, startOfWeek(today, weekStart));
      const lastWeek = sameDay(r.start, addDays(startOfWeek(today, weekStart), -7));
      const span = `${dayMonth(r.start)} to ${dayMonth(addDays(r.end, -1))}`;
      return {
        phrase: thisWeek ? "this week" : lastWeek ? "last week" : `the week of ${span}`,
        name: thisWeek ? "This week" : lastWeek ? "Last week" : `Week of ${span}`,
        before: "the week before",
        period: "a week",
        current,
      };
    }
    case "month": {
      const m = monthLong(r.start);
      const prev = monthLong(addDays(r.start, -1));
      const year = r.start.getFullYear() !== today.getFullYear() ? ` ${r.start.getFullYear()}` : "";
      return { phrase: `in ${m}${year}`, name: `${m}${year}`, before: prev, period: "a month", current };
    }
    default: {
      const span = `${dayMonth(r.start)} to ${dayMonth(addDays(r.end, -1))}`;
      return { phrase: `from ${span}`, name: span, before: `the ${n} days before`, period: `${n} days`, current };
    }
  }
}
