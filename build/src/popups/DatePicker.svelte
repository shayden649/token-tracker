<script lang="ts">
  // Custom dates: presets on the left, two months to pick a range from. The
  // screen behind doesn't change until "Show these dates" is pressed.
  import { app } from "../lib/app.svelte.ts";
  import { addDays, addMonths, dayCount, dayKey, sameDay, spanLabel, startOfDay, startOfMonth, startOfWeek } from "../lib/dates.ts";
  import { dayShort, monthLong } from "../lib/format.ts";
  import Popup from "../components/Popup.svelte";

  const today = app.today;
  // Start from the custom dates, or the range on screen; a range that is still
  // running starts as the last 7 days instead.
  const initial =
    app.kind === "custom" && app.custom
      ? app.custom
      : app.range.end > addDays(today, 1)
        ? { start: addDays(today, -6), end: addDays(today, 1) }
        : { start: app.range.start, end: app.range.end };
  let start = $state(startOfDay(initial.start));
  let end = $state<Date | null>(minDate(addDays(initial.end, -1), today));
  let hover = $state<Date | null>(null);
  /** The month on the right. */
  let right = $state(startOfMonth(minDate(addDays(initial.end, -1), today)));
  const left = $derived(addMonths(right, -1));

  function minDate(a: Date, b: Date) {
    return a < b ? a : b;
  }

  const earliest = $derived(app.snap?.earliest_hour ? startOfDay(new Date(app.snap.earliest_hour * 1000)) : addDays(today, -89));
  const presets = $derived([
    { id: "7", name: "Last 7 days", start: addDays(today, -6), end: today },
    { id: "21", name: "Last 3 weeks", start: addDays(today, -20), end: today },
    { id: "30", name: "Last 30 days", start: addDays(today, -29), end: today },
    { id: "this-month", name: "This month", start: startOfMonth(today), end: today },
    { id: "last-month", name: "Last month", start: addMonths(today, -1), end: addDays(startOfMonth(today), -1) },
    { id: "all", name: "Since I started", start: earliest, end: today },
  ]);
  const activePreset = $derived(presets.find((p) => end && sameDay(p.start, start) && sameDay(p.end, end))?.id ?? null);

  function usePreset(p: { start: Date; end: Date }) {
    start = p.start;
    end = p.end;
    right = startOfMonth(p.end);
  }

  function pick(d: Date) {
    if (end === null) {
      if (d < start) {
        end = start;
        start = d;
      } else end = d;
    } else {
      start = d;
      end = null;
    }
  }

  const shownEnd = $derived(end ?? (hover && hover >= start ? hover : start));
  const shownStart = $derived(end === null && hover && hover < start ? hover : start);
  const lastEnd = $derived(end ?? start);
  const summary = $derived(`${spanLabel(start, addDays(lastEnd, 1)).replace(/ \d{4}$/, "")}, ${dayCount({ start, end: addDays(lastEnd, 1) })} ${sameDay(start, lastEnd) ? "day" : "days"}`);

  function grid(month: Date): (Date | null)[] {
    const first = startOfMonth(month);
    const lead = (first.getDay() - app.weekStart + 7) % 7;
    const cells: (Date | null)[] = Array.from({ length: lead }, () => null);
    for (let d = first; d.getMonth() === first.getMonth(); d = addDays(d, 1)) cells.push(d);
    return cells;
  }
  const weekdayNames = $derived(Array.from({ length: 7 }, (_, i) => dayShort(addDays(startOfWeek(today, app.weekStart), i)).slice(0, 2)));

  const inRange = (d: Date) => d >= shownStart && d <= shownEnd;
  const isEnd = (d: Date) => sameDay(d, shownStart) || sameDay(d, shownEnd);

  function apply() {
    app.setCustom(start, addDays(lastEnd, 1));
    app.modal = null;
  }
</script>

<Popup label="Pick dates" width={760} place="top-right" onclose={() => (app.modal = null)}>
  <div class="px-6 pt-6 pb-5">
    <div class="flex items-baseline justify-between gap-4">
      <h2 class="text-heading font-bold">Pick dates</h2>
      <p class="text-body muted tabular" aria-live="polite">{summary}</p>
    </div>

    <div class="mt-5 grid gap-6 md:grid-cols-[150px_1fr]">
      <ul class="flex flex-row flex-wrap gap-1 md:flex-col" aria-label="Quick picks">
        {#each presets as p (p.id)}
          <li>
            <button
              class={["min-h-[40px] w-full rounded-pill px-[14px] text-left text-small", activePreset === p.id ? "chip-on" : "hover:bg-tile"]}
              aria-pressed={activePreset === p.id}
              onclick={() => usePreset(p)}>{p.name}</button
            >
          </li>
        {/each}
      </ul>

      <div class="grid gap-6 sm:grid-cols-2">
        {#each [left, right] as month, mi (dayKey(month))}
          <div>
            <div class="flex h-[36px] items-center justify-between">
              {#if mi === 0}
                <button class="arrow" aria-label="Earlier months" onclick={() => (right = addMonths(right, -1))}>
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6" /></svg>
                </button>
              {:else}<span class="w-[36px]"></span>{/if}
              <h3 class="font-semibold">{monthLong(month)} {month.getFullYear()}</h3>
              {#if mi === 1}
                <button class="arrow" aria-label="Later months" disabled={addMonths(right, 1) > today} onclick={() => (right = addMonths(right, 1))}>
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6" /></svg>
                </button>
              {:else}<span class="w-[36px]"></span>{/if}
            </div>
            <div class="mt-3 grid grid-cols-7 gap-y-[4px] text-center" role="grid" aria-label="{monthLong(month)} {month.getFullYear()}">
              {#each weekdayNames as w, i (i)}<span class="pb-1 text-small muted" aria-hidden="true">{w}</span>{/each}
              {#each grid(month) as d, i (d ? dayKey(d) : `blank-${i}`)}
                {#if d}
                  {@const future = d > today}
                  <button
                    class="day mx-auto"
                    class:range={inRange(d) && !isEnd(d)}
                    class:end={isEnd(d)}
                    class:today={sameDay(d, today)}
                    disabled={future}
                    aria-pressed={inRange(d)}
                    aria-label="{d.getDate()} {monthLong(d)}{future ? ', no data yet' : ''}"
                    onclick={() => pick(d)}
                    onmouseenter={() => (hover = d)}
                    onmouseleave={() => (hover = null)}>{d.getDate()}</button
                  >
                {:else}
                  <span></span>
                {/if}
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </div>

    <div class="mt-5 flex flex-wrap items-center justify-between gap-4 border-t-2 border-tile pt-5">
      <p class="text-small muted">{end === null ? "Pick the last day." : "Dates after today have no data yet."}</p>
      <div class="flex gap-3">
        <button class="btn" onclick={() => (app.modal = null)}>Cancel</button>
        <button class="btn btn-primary" data-autofocus onclick={apply}>Show these dates</button>
      </div>
    </div>
  </div>
</Popup>

<style>
  .arrow {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 999px;
    background: var(--color-tile);
  }
  .arrow:disabled {
    opacity: 0.4;
  }
  .day {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
    border: 0;
    background: transparent;
  }
  .day:hover:not(:disabled):not(.end) {
    background: var(--color-tile);
  }
  .day.range {
    background: var(--color-track);
  }
  .day.end {
    background: var(--color-ink);
    color: var(--color-on-dark);
    font-weight: 700;
  }
  .day.today {
    box-shadow: 0 0 0 3px var(--color-signal);
  }
  .day:disabled {
    color: var(--color-ink-muted);
    opacity: 0.45;
    cursor: default;
  }
</style>
