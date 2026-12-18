// How numbers, money and times read on screen.

/** 48.6M, 4.1M, 0.9M, 35.2K, 820. */
export function tokens(n: number): string {
  const a = Math.abs(n);
  if (a >= 1e9) return `${trim(n / 1e9)}B`;
  if (a >= 1e5) return `${(n / 1e6).toFixed(1)}M`;
  if (a >= 1e3) return `${(n / 1e3).toFixed(1)}K`;
  return `${Math.round(n)}`;
}

function trim(v: number): string {
  return v >= 100 ? v.toFixed(0) : v.toFixed(1);
}

const usd = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD", minimumFractionDigits: 2, maximumFractionDigits: 2 });

/** $212.40, $1,234.50. */
export function money(n: number): string {
  return usd.format(n);
}

/** Prices per million tokens: $15, $0.30, $1.50, $18.75. */
export function price(n: number): string {
  if (Number.isInteger(n)) return `$${n}`;
  return `$${n.toFixed(n < 0.01 ? 3 : 2)}`;
}

/** "4.6 times", "12 times". */
export function times(n: number): string {
  return `${n >= 10 ? Math.round(n) : n.toFixed(1)} times`;
}

export function pct(n: number): string {
  return `${Math.round(n)}%`;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS_LONG = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const DAYS_LONG = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

export const monthShort = (d: Date) => MONTHS[d.getMonth()];
export const monthLong = (d: Date) => MONTHS_LONG[d.getMonth()];
export const dayShort = (d: Date) => DAYS[d.getDay()];
export const dayLong = (d: Date) => DAYS_LONG[d.getDay()];

/** "7 Dec". */
export const dayMonth = (d: Date) => `${d.getDate()} ${monthShort(d)}`;
/** "7 Dec 2026". */
export const fullDate = (d: Date) => `${d.getDate()} ${monthShort(d)} ${d.getFullYear()}`;
/** "Mon 7 Dec 2026". */
export const weekdayDate = (d: Date) => `${dayShort(d)} ${fullDate(d)}`;

/** "11:40 pm", "9:00 am". */
export function clock(d: Date): string {
  let h = d.getHours();
  const m = d.getMinutes();
  const ap = h >= 12 ? "pm" : "am";
  h = h % 12 || 12;
  return `${h}:${String(m).padStart(2, "0")} ${ap}`;
}

/** "3pm", "12am" for hour axes. */
export function hourLabel(h: number): string {
  const ap = h >= 12 ? "pm" : "am";
  return `${h % 12 || 12}${ap}`;
}

/** "1 h 48 min", "2 days 11 hours", "40 min". */
export function duration(ms: number): string {
  const min = Math.max(0, Math.round(ms / 60000));
  if (min < 60) return `${min} min`;
  const h = Math.floor(min / 60);
  if (h < 24) return `${h} h ${min % 60} min`;
  const d = Math.floor(h / 24);
  const rh = h % 24;
  return `${d} ${d === 1 ? "day" : "days"}${rh ? ` ${rh} ${rh === 1 ? "hour" : "hours"}` : ""}`;
}

/** "now", "2 min ago", "3 h ago", "2 days ago". */
export function ago(ms: number | null | undefined, now = Date.now()): string {
  if (!ms) return "never";
  const s = Math.max(0, now - ms) / 1000;
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  const d = Math.floor(s / 86400);
  return `${d} ${d === 1 ? "day" : "days"} ago`;
}

/** A display name for a model id: claude-opus-5-5 -> Opus 5.5, claude-3-5-sonnet -> Sonnet 3.5. */
export function modelName(id: string): string {
  let fast = false;
  let s = id.trim();
  if (s.endsWith("-fast")) {
    fast = true;
    s = s.slice(0, -5);
  }
  const parts = s.replace(/^(claude|gpt|gemini|grok)-/, "").split(/[-_]/).filter(Boolean);
  const words: string[] = [];
  const nums: string[] = [];
  for (const p of parts) {
    if (/^\d{8}$/.test(p)) continue; // a date
    if (/^\d+$/.test(p)) nums.push(p);
    else words.push(p.charAt(0).toUpperCase() + p.slice(1));
  }
  const name = [words.join(" "), nums.join(".")].filter(Boolean).join(" ") || id;
  return fast ? `${name} fast` : name;
}
