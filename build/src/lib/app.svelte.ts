// The app's live state: what the Rust side reports, the rows for the dates on
// screen, and the choices the user has made (screen, range, filters).

import { api, onChanged } from "./api.ts";
import type { MachineView, ModelPrice, RangeKind, Screen, Snapshot, UsageRow } from "./types.ts";
import { addDays, rangeFor, previousRange, startOfDay, startOfWeek, stepAnchor, dayCount, sameDay, unix, type Range } from "./dates.ts";
import { applyFilter, priceIndex, type PriceIndex } from "./data.ts";

export type Modal =
  | { kind: "dates" }
  | { kind: "prices"; provider: string }
  | { kind: "add-provider"; id: string | null }
  | {
      kind: "confirm";
      title: string;
      body: string;
      action: string;
      danger?: boolean;
      run: () => Promise<void> | void;
    };

export type SplitBy = "model" | "computer" | "tool";

const DAY = 86400;

class AppState {
  snap = $state<Snapshot | null>(null);
  rows = $state.raw<UsageRow[]>([]);
  loadError = $state<string | null>(null);

  screen = $state<Screen>("home");
  kind = $state<RangeKind>("week");
  anchor = $state<Date>(startOfDay(new Date()));
  custom = $state<{ start: Date; end: Date } | null>(null);
  /** The last day the Home calendar shows. */
  calEnd = $state<Date>(startOfDay(new Date()));
  provider = $state("all");
  computer = $state("both");
  splitBy = $state<SplitBy>("model");
  modal = $state<Modal | null>(null);
  now = $state(Date.now());
  toast = $state<{ text: string; error?: boolean } | null>(null);
  /** Set by the dock's "Set up sync" during first run, to open that step. */
  wantSync = $state(false);

  weekStart = $derived(this.snap?.settings.week_start ?? 1);
  today = $derived(startOfDay(new Date(this.now)));
  range: Range = $derived(rangeFor(this.kind, this.anchor, this.weekStart, this.custom));
  previous: Range = $derived(previousRange(this.range));

  /** Five week rows, ending with the week of calEnd. */
  calendar = $derived.by(() => {
    const lastWeek = startOfWeek(this.calEnd, this.weekStart);
    return { start: addDays(lastWeek, -28), end: addDays(lastWeek, 7) };
  });

  enabled = $derived(new Set((this.snap?.providers ?? []).filter((p) => p.enabled).map((p) => p.id)));
  self = $derived<MachineView | undefined>(this.snap?.machines.find((m) => m.is_self));
  others = $derived<MachineView[]>(this.snap?.machines.filter((m) => !m.is_self) ?? []);
  syncFailing = $derived(!!this.snap?.sync.configured && !!this.snap?.sync.error);
  /** While sync fails, every screen shows this computer only. */
  computerShown = $derived(this.syncFailing ? (this.self?.id ?? "both") : this.computer);
  prices = $derived<PriceIndex>(priceIndex(this.snap?.prices ?? []));

  /** Rows for the filters on screen, all loaded dates. */
  filtered = $derived(applyFilter(this.rows, { provider: this.provider, computer: this.computerShown }, this.enabled));

  #loading = false;
  #again = false;
  #timer: ReturnType<typeof setTimeout> | null = null;

  /** The dates any screen might need: the range, the one before, the calendar and the last eight days for limits. */
  span() {
    const starts = [this.range.start, this.previous.start, this.calendar.start, addDays(this.today, -8)];
    const ends = [this.range.end, this.calendar.end, addDays(this.today, 1)];
    const from = Math.min(...starts.map((d) => unix(d)));
    const to = Math.max(...ends.map((d) => unix(d)));
    return { from: from - DAY, to: to + DAY };
  }

  async start() {
    await this.reload();
    onChanged(() => this.soon());
    setInterval(() => (this.now = Date.now()), 20_000);
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden) {
        this.now = Date.now();
        this.soon();
      }
    });
  }

  /** Reloads after a short pause, so a burst of changes loads once. */
  soon(ms = 700) {
    if (this.#timer) return;
    this.#timer = setTimeout(() => {
      this.#timer = null;
      this.reload();
    }, ms);
  }

  async reload() {
    if (this.#loading) {
      this.#again = true;
      return;
    }
    this.#loading = true;
    try {
      const snap = await api.state();
      this.snap = snap;
      const { from, to } = this.span();
      this.rows = await api.usage(from, to);
      this.loadError = null;
    } catch (e) {
      this.loadError = String(e);
    } finally {
      this.#loading = false;
      if (this.#again) {
        this.#again = false;
        this.reload();
      }
    }
  }

  /** Called when the dates on screen change: loads rows if they aren't loaded. */
  #lastSpan = "";
  async ensureRows() {
    const s = this.span();
    const key = `${s.from}-${s.to}`;
    if (key === this.#lastSpan) return;
    this.#lastSpan = key;
    try {
      this.rows = await api.usage(s.from, s.to);
    } catch (e) {
      this.loadError = String(e);
    }
  }

  apply(snap: Snapshot) {
    this.snap = snap;
    this.soon(50);
  }

  go(screen: Screen) {
    this.screen = screen;
    this.modal = null;
  }

  say(text: string, error = false) {
    this.toast = { text, error };
    setTimeout(() => {
      if (this.toast?.text === text) this.toast = null;
    }, error ? 6000 : 3500);
  }

  // ---------- dates ----------

  setKind(kind: RangeKind) {
    if (kind === "custom") {
      this.modal = { kind: "dates" };
      return;
    }
    this.kind = kind;
    this.followCalendar();
  }

  /** Selects a day, for example a tile on the calendar. */
  pick(day: Date) {
    if (this.kind === "custom") this.kind = "week";
    this.anchor = startOfDay(day);
  }

  setCustom(start: Date, endExclusive: Date) {
    this.custom = { start: startOfDay(start), end: startOfDay(endExclusive) };
    this.kind = "custom";
    this.anchor = addDays(this.custom.end, -1);
    this.followCalendar();
  }

  /** Keeps the selected dates on the Home calendar. */
  followCalendar() {
    const last = addDays(this.range.end, -1);
    if (last < this.calendar.start || last >= this.calendar.end) this.calEnd = last > this.today ? this.today : last;
  }

  /** Home pages the calendar five weeks at a time; other screens step the range. */
  step(dir: number) {
    if (this.screen === "home") {
      const end = addDays(this.calEnd, 35 * dir);
      this.calEnd = end > this.today ? this.today : end;
      if (this.kind !== "custom") {
        const a = addDays(this.anchor, 35 * dir);
        this.anchor = a > this.today ? this.today : a;
      }
      return;
    }
    if (this.kind === "custom" && this.custom) {
      const n = dayCount(this.custom);
      this.custom = { start: addDays(this.custom.start, n * dir), end: addDays(this.custom.end, n * dir) };
      this.anchor = addDays(this.custom.end, -1);
    } else {
      const a = stepAnchor(this.kind, this.anchor, dir, this.custom);
      this.anchor = a > this.today && dir > 0 ? this.today : a;
    }
    this.followCalendar();
  }

  canStepForward = $derived(this.screen === "home" ? this.calendar.end <= this.today : this.range.end <= this.today);

  atToday = $derived(
    this.screen === "home"
      ? this.calendar.end > this.today && (this.kind === "custom" ? this.range.end > this.today : sameDay(this.anchor, this.today))
      : this.range.end > this.today && (this.kind !== "day" || sameDay(this.anchor, this.today)),
  );

  jumpToToday() {
    if (this.kind === "custom" && this.custom) {
      const n = dayCount(this.custom);
      const end = addDays(this.today, 1);
      this.custom = { start: addDays(end, -n), end };
    }
    this.anchor = this.today;
    this.calEnd = this.today;
  }

  // ---------- filters ----------

  machineName(id: string): string {
    if (id === "account") return "API (account)";
    return this.snap?.machines.find((m) => m.id === id)?.name ?? "Other computer";
  }

  providerName(id: string): string {
    return this.snap?.providers.find((p) => p.id === id)?.name ?? this.snap?.planned.find((p) => p.id === id)?.name ?? id;
  }

  /** Providers on screen: the selected one, or every one that's on. */
  shownProviders = $derived((this.snap?.providers ?? []).filter((p) => p.enabled && (this.provider === "all" || this.provider === p.id)));

  priceTable(provider: string): ModelPrice[] {
    return this.snap?.prices.find((t) => t.provider === provider)?.models ?? [];
  }
}

export const app = new AppState();
