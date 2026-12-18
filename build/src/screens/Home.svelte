<script lang="ts">
  // Home: five weeks of days as a bar calendar, the dark summary of the
  // selected dates, and today's limits.
  import { app } from "../lib/app.svelte.ts";
  import { addDays, containsDay, dayKey, sameDay, spanLabel } from "../lib/dates.ts";
  import { byDay, groupBy, inSpan, totals } from "../lib/data.ts";
  import { dayMonth, dayShort, money, modelName, tokens } from "../lib/format.ts";
  import Meter from "../components/Meter.svelte";
  import LimitsToday from "../components/LimitsToday.svelte";

  const weeks = $derived(Array.from({ length: 5 }, (_, w) => Array.from({ length: 7 }, (_, d) => addDays(app.calendar.start, w * 7 + d))));
  const perDay = $derived(byDay(inSpan(app.filtered, app.calendar.start, app.calendar.end), app.prices));
  const max = $derived(Math.max(1, ...[...perDay.values()].map((b) => b.tokens)));
  const weekdays = $derived(weeks[0].map((d) => dayShort(d)));

  const inRange = $derived(inSpan(app.filtered, app.range.start, app.range.end));
  const sum = $derived(totals(inRange, app.prices));
  const models = $derived(groupBy(inRange, app.prices, (r) => `${r.provider}|${r.model}`).sort((a, b) => b.t.cost - a.t.cost || b.t.tokens - a.t.tokens));
  // At most three rows, as in the design: with four or more models, the top two
  // and one "N more models" row, so the card never pushes Home past the window.
  const shownModels = $derived(models.length > 3 ? models.slice(0, 2) : models);
  const otherModels = $derived(models.length > 3 ? models.slice(2) : []);
  const otherTotal = $derived(otherModels.reduce((a, m) => ({ tokens: a.tokens + m.t.tokens, cost: a.cost + m.t.cost }), { tokens: 0, cost: 0 }));
  const topCost = $derived(Math.max(...models.map((m) => m.t.cost), 0));
  const topTokens = $derived(Math.max(...models.map((m) => m.t.tokens), 1));
  const share = (m: { tokens: number; cost: number }) => (topCost > 0 ? (m.cost / topCost) * 100 : (m.tokens / topTokens) * 100);

  const heading = $derived.by(() => {
    const r = app.range;
    let h: string;
    if (r.kind === "week") h = `Week of ${dayMonth(r.start)} to ${dayMonth(addDays(r.end, -1))}`;
    else if (r.kind === "day") h = `${dayShort(r.start)} ${dayMonth(r.start)}`;
    else if (r.kind === "month") h = r.start.toLocaleString("en-GB", { month: "long", year: "numeric" });
    else h = spanLabel(r.start, r.end);
    if (app.computerShown !== "both") h += `, ${app.machineName(app.computerShown)} only`;
    return h;
  });

  const openLabel = $derived(
    app.kind === "week" ? "Open this week" : app.kind === "day" ? "Open this day" : app.kind === "month" ? "Open this month" : "Open these dates",
  );
  const priceProvider = $derived(app.shownProviders[0]?.id ?? "claude");

  /** Selected tiles get an outline; a week is outlined as a whole row. */
  const weekSelected = (week: Date[]) => app.kind === "week" && sameDay(week[0], app.range.start);
  const tileSelected = (d: Date) => app.kind !== "week" && containsDay(app.range, d);

  function barHeight(n: number) {
    return `${Math.max(0.08, n / max) * 100}%`;
  }
</script>

<div class="grid gap-5 wide:min-h-full wide:grid-cols-[minmax(0,770fr)_minmax(0,506fr)]">
  <!-- The calendar -->
  <section class="card flex min-w-0 flex-col !px-6">
    <h2 class="text-title font-bold tracking-tight">Your last five weeks</h2>
    <p class="mt-[6px] text-body muted">Taller bars used more tokens. Select a week to see its totals.</p>

    <div class="mt-[14px] grid grid-cols-7 gap-[10px] px-[10px] text-small muted" aria-hidden="true">
      {#each weekdays as w, i (i)}<span class="pl-[10px]">{w}</span>{/each}
    </div>

    <div class="mt-[6px] flex min-h-[420px] flex-1 flex-col gap-[8px]" role="grid" aria-label="Tokens per day, five weeks">
      {#each weeks as week (dayKey(week[0]))}
        <div
          class="grid min-h-[104px] flex-1 grid-cols-7 wide:min-h-[78px] gap-[10px] rounded-week border-[3px] p-[7px] transition-colors"
          class:border-ink={weekSelected(week)}
          class:border-transparent={!weekSelected(week)}
          role="row"
        >
          {#each week as d (dayKey(d))}
            {@const b = perDay.get(dayKey(d))}
            {@const n = b?.tokens ?? 0}
            {@const future = d > app.today}
            {@const today = sameDay(d, app.today)}
            <button
              class="tile relative flex min-w-0 flex-col rounded-tile bg-tile p-[10px] text-left"
              class:today
              class:picked={tileSelected(d)}
              class:opacity-50={future}
              disabled={future}
              role="gridcell"
              aria-selected={weekSelected(week) || tileSelected(d)}
              aria-label="{dayShort(d)} {dayMonth(d)}: {future ? 'still to come' : n ? `${tokens(n)} tokens` : 'no tokens'}"
              onclick={() => app.pick(d)}
            >
              <span class="flex items-baseline justify-between gap-1">
                <span class="text-small">{d.getDate()}</span>
                {#if !future}<span class="text-small font-bold tabular">{n ? tokens(n) : "None"}</span>{/if}
              </span>
              <span class="relative mt-2 block flex-1">
                {#if future}
                  <!-- nothing yet -->
                {:else if n > 0}
                  <span class="absolute inset-x-0 bottom-0 block rounded-bar bg-accent" style:height={barHeight(n)} style:min-height="5px"></span>
                {:else}
                  <span class="absolute inset-x-0 bottom-0 block h-[3px] rounded-full bg-track"></span>
                {/if}
              </span>
            </button>
          {/each}
        </div>
      {/each}
    </div>

    <div class="mt-4 flex items-center justify-between px-1 text-small muted">
      <span class="flex items-end gap-2">
        Fewer tokens
        <span class="flex items-end gap-[3px]" aria-hidden="true">
          <span class="h-[3px] w-[12px] rounded-full bg-accent"></span>
          <span class="h-[8px] w-[12px] rounded-[3px] bg-accent"></span>
          <span class="h-[14px] w-[12px] rounded-[3px] bg-accent"></span>
          <span class="h-[20px] w-[12px] rounded-[3px] bg-accent"></span>
        </span>
        More tokens
      </span>
      <span class="flex items-center gap-2"><span class="h-[16px] w-[16px] rounded-[5px] border-2 border-signal"></span>Today</span>
    </div>
  </section>

  <!-- Side column -->
  <div class="flex min-w-0 flex-col gap-5">
    <section class="dark-card" aria-live="polite">
      <h2 class="text-label font-semibold text-on-dark-muted">{heading}</h2>
      <p class="mt-3 flex items-baseline gap-[10px]">
        <span class="text-figure font-bold tracking-tight tabular">{tokens(sum.tokens)}</span>
        <span class="text-body text-on-dark-muted">tokens</span>
      </p>
      <p class="mt-1 flex items-baseline gap-[10px]">
        <span class="text-figure font-bold tracking-tight tabular">{money(sum.cost)}</span>
        <span class="text-body text-on-dark-muted">at API prices</span>
      </p>

      {#if models.length}
        <ul class="mt-3 flex flex-col gap-[10px]">
          {#each shownModels as m (m.key)}
            {@const [prov, model] = m.key.split("|")}
            <li>
              <div class="flex justify-between gap-3 font-semibold tabular">
                <span class="truncate">{modelName(model)}{app.shownProviders.length > 1 ? ` (${app.providerName(prov)})` : ""}, {tokens(m.t.tokens)}</span>
                <span>{m.t.unpricedTokens >= m.t.tokens ? "No price yet" : money(m.t.cost)}</span>
              </div>
              <div class="mt-[6px]"><Meter value={share(m.t)} height={10} dark label="{modelName(model)} share of cost" /></div>
            </li>
          {/each}
          {#if otherModels.length}
            <li>
              <div class="flex justify-between gap-3 font-semibold tabular">
                <span>{otherModels.length} more {otherModels.length === 1 ? "model" : "models"}, {tokens(otherTotal.tokens)}</span>
                <span>{money(otherTotal.cost)}</span>
              </div>
              <div class="mt-[6px]"><Meter value={share(otherTotal)} height={10} dark label="Other models share of cost" /></div>
            </li>
          {/if}
        </ul>
        {#if sum.unpricedTokens > 0}
          <p class="mt-3 text-small text-on-dark-muted">{tokens(sum.unpricedTokens)} tokens have no price yet, so cost leaves them out.</p>
        {/if}
      {:else}
        <p class="mt-4 text-on-dark-muted">No tokens used on these dates.</p>
      {/if}

      <div class="mt-4 flex flex-wrap gap-3">
        <button class="btn btn-light" onclick={() => app.go("usage")}>{openLabel}</button>
        <button class="btn btn-ghost-light" onclick={() => (app.modal = { kind: "prices", provider: priceProvider })}>Edit price table</button>
      </div>
    </section>

    <LimitsToday />
  </div>
</div>

<style>
  .tile {
    border: 3px solid transparent;
    transition: border-color 120ms;
  }
  .tile:hover:not(:disabled) {
    border-color: var(--color-track);
  }
  .tile.picked {
    border-color: var(--color-ink);
  }
  .tile.today {
    border-color: var(--color-signal);
  }
  .tile:disabled {
    cursor: default;
  }
</style>
