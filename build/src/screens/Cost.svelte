<script lang="ts">
  // Cost: what the tokens would cost at API prices, by model and kind of token
  // and by day; how that compares with the plan; the price table.
  import { app } from "../lib/app.svelte.ts";
  import { cacheWrite5m, emptyTotals, groupBy, inSpan, planCost, totals, unpricedModels, type Totals } from "../lib/data.ts";
  import { series } from "../lib/chart.ts";
  import { dayCount } from "../lib/dates.ts";
  import { money, modelName, price, times, tokens } from "../lib/format.ts";
  import { rangeWords } from "../lib/words.ts";
  import { barStyle, busiest, tokensOf, useOf } from "../lib/view.ts";
  import Bars from "../components/Bars.svelte";

  const words = $derived(rangeWords(app.range, app.today, app.weekStart));
  const rows = $derived(inSpan(app.filtered, app.range.start, app.range.end));
  const sum = $derived(totals(rows, app.prices));
  const chart = $derived(series(app.range, rows, app.prices, { metric: "cost", format: money, now: new Date(app.now), weekLabels: "day" }));
  const style = $derived(barStyle(chart.bars.length));
  const multi = $derived(app.shownProviders.length > 1);

  // ----- the table -----
  const byModel = $derived(
    groupBy(rows, app.prices, (r) => `${r.provider}|${r.model}`)
      .filter((g) => g.t.unpricedTokens < g.t.tokens)
      .sort((a, b) => b.t.cost - a.t.cost),
  );
  const tableRows = $derived.by(() => {
    if (byModel.length <= 5) return byModel.map((g) => ({ key: g.key, t: g.t }));
    const rest = emptyTotals();
    for (const g of byModel.slice(4)) {
      rest.cost += g.t.cost;
      rest.costKinds.input += g.t.costKinds.input;
      rest.costKinds.output += g.t.costKinds.output;
      rest.costKinds.cacheWrite += g.t.costKinds.cacheWrite;
      rest.costKinds.cacheRead += g.t.costKinds.cacheRead;
    }
    return [...byModel.slice(0, 4).map((g) => ({ key: g.key, t: g.t })), { key: "__other", t: rest }];
  });
  const missing = $derived(unpricedModels(rows, app.prices));
  function rowName(key: string) {
    if (key === "__other") return `${byModel.length - 4} more models`;
    const [p, m] = key.split("|");
    return multi ? `${modelName(m)} (${app.providerName(p)})` : modelName(m);
  }

  // ----- the plan -----
  const planRows = $derived(rows.filter((r) => r.machine !== "account"));
  const planUse = $derived(totals(planRows, app.prices).cost);
  const monthly = $derived(app.snap?.settings.plan_price_month ?? 0);
  const planName = $derived.by(() => {
    const p = app.snap?.providers.find((x) => x.id === "claude");
    const name = app.snap?.settings.plan_name ?? "";
    return p ? `${p.name} ${name}`.trim() : name;
  });
  const planPeriod = $derived(app.range.kind === "custom" ? dayCount(app.range) : 0);
  const plan = $derived(planCost(monthly, app.range.kind, planPeriod || 1));
  const ratio = $derived(plan > 0 ? planUse / plan : 0);
  const periodWord = $derived(app.range.kind === "day" ? "a day" : app.range.kind === "week" ? "a week" : app.range.kind === "month" ? "a month" : `${planPeriod} days`);
  const useWord = $derived(useOf(words, app.range.kind));
  const barMax = $derived(Math.max(planUse, plan, 0.01));

  // ----- the price table card -----
  const priceProvider = $derived(app.shownProviders[0]?.id ?? "claude");
  const table = $derived(app.snap?.prices.find((t) => t.provider === priceProvider));
  const usedModels = $derived(new Set(app.filtered.filter((r) => r.provider === priceProvider).map((r) => r.model)));
  const priceRows = $derived.by(() => {
    const models = table?.models ?? [];
    const used = models.filter((m) => usedModels.has(m.model));
    return (used.length ? used : models).slice(0, Math.max(2, 4 - newModels.length));
  });
  const newModels = $derived(unpricedModels(app.filtered.filter((r) => r.provider === priceProvider), app.prices));
  const checkedWord = $derived(table ? (table.edited ? "Edited by you." : `Checked against ${app.providerName(priceProvider) === "Claude" ? "Anthropic" : app.providerName(priceProvider)}'s price page on ${table.checked}.`) : "");

  const kindsOf = (t: Totals) => [t.costKinds.input, t.costKinds.output, t.costKinds.cacheWrite, t.costKinds.cacheRead];
</script>

<div class="grid gap-5 wide:min-h-full wide:grid-cols-[minmax(0,836fr)_minmax(0,440fr)]">
  <section class="card flex min-w-0 flex-col">
    <div class="flex items-start justify-between gap-6">
      <div class="min-w-0">
        <h2 class="text-title font-bold tracking-tight">Cost at API prices</h2>
        <p class="mt-[6px] text-body muted">
          What {tokensOf(words, app.range.kind)} would cost{words.current ? " so far" : ""}, if you paid for each one.
        </p>
      </div>
      <p class="shrink-0 text-figure font-bold tracking-tight tabular">{money(sum.cost)}</p>
    </div>

    <div class="mt-5 overflow-x-auto">
      <div class="min-w-[600px] tabular" role="table" aria-label="Cost by model and kind of token">
        <div class="cost-row text-small muted" role="row">
          <span role="columnheader">Model</span><span role="columnheader">Input</span><span role="columnheader">Output</span><span role="columnheader">Cache write</span
          ><span role="columnheader">Cache read</span><span role="columnheader">Total</span>
        </div>
        {#each tableRows as g, i (g.key)}
          <div class="cost-row h-[52px]" class:bg-tile={i % 2 === 0} role="row">
            <span class="font-semibold" role="cell">{rowName(g.key)}</span>
            {#each kindsOf(g.t) as v, k (k)}<span role="cell">{money(v)}</span>{/each}
            <span class="font-bold" role="cell">{money(g.t.cost)}</span>
          </div>
        {/each}
        {#each missing as m (m.provider + m.model)}
          <div class="cost-row h-[52px] bg-signal-soft" role="row">
            <span class="truncate font-semibold" role="cell">{modelName(m.model)}</span>
            <span class="col-span-4 text-small" role="cell">Needs prices. Its {tokens(m.tokens)} tokens are left out of cost.</span>
            <span role="cell"><button class="link text-small" onclick={() => (app.modal = { kind: "prices", provider: m.provider })}>Add prices</button></span>
          </div>
        {/each}
        {#if !tableRows.length && !missing.length}
          <p class="px-4 py-4 muted">No tokens used on these dates.</p>
        {/if}
        <div class="cost-row mt-[2px] h-[54px] border-t-2 border-ink font-bold" role="row">
          <span role="cell">All models</span>
          {#each kindsOf(sum) as v, k (k)}<span role="cell">{money(v)}</span>{/each}
          <span role="cell">{money(sum.cost)}</span>
        </div>
      </div>
    </div>

    <div class="mt-4 flex h-[300px] flex-col rounded-week bg-tile px-5 pt-4 pb-4 wide:h-auto wide:min-h-[250px] wide:flex-1">
      <div class="flex flex-wrap items-baseline justify-between gap-3">
        <h3 class="text-label font-semibold">Cost by {chart.hourly ? "hour" : "day"}</h3>
        {#if chart.peak}<span class="text-small muted">{busiest(chart, words, "cost the most")}: {money(chart.peak.value)}</span>{/if}
      </div>
      <div class="mt-3 min-h-0 flex-1">
        <Bars bars={chart.bars} gap={style.gap} radius={style.radius} title="Cost per {chart.hourly ? 'hour' : 'day'}" />
      </div>
    </div>
  </section>

  <div class="flex min-w-0 flex-col gap-5">
    <section class="dark-card">
      <h2 class="text-label font-semibold text-on-dark-muted">Compared with your plan</h2>
      {#if plan > 0}
        <p class="mt-2 text-figure font-bold tracking-tight tabular">{ratio >= 1 ? times(ratio) : `${Math.round(ratio * 100)}%`}</p>
        <p class="mt-2 font-semibold">
          {useWord} is worth {ratio >= 1 ? times(ratio) : `${Math.round(ratio * 100)}% of`} what {planName} costs for {periodWord}.
        </p>
        <div class="mt-3 grid grid-cols-[auto_1fr_auto] items-center gap-x-4 gap-y-2 text-small">
          <span class="text-on-dark-muted">API prices</span>
          <span class="h-[14px] rounded-pill bg-accent-soft" style:width="{Math.max(3, (planUse / barMax) * 100)}%"></span>
          <span class="text-right font-bold tabular">{money(planUse)}</span>
          <span class="text-on-dark-muted">Plan, {periodWord}</span>
          <span class="h-[14px] rounded-pill bg-on-dark" style:width="{Math.max(3, (plan / barMax) * 100)}%"></span>
          <span class="text-right font-bold tabular">{money(plan)}</span>
        </div>
        <p class="mt-4 text-small text-on-dark-muted">
          Plan price is {money(monthly).replace(".00", "")} a month, set in Settings.{#if sum.cost - planUse > 0.005}&nbsp;API use ({money(sum.cost - planUse)}) is billed separately, so it's left out.{/if}
        </p>
      {:else}
        <p class="mt-3 text-on-dark-muted">Add what your plan costs a month to compare.</p>
        <button class="btn btn-light mt-4" onclick={() => app.go("settings")}>Open settings</button>
      {/if}
    </section>

    <section class="card flex min-w-0 flex-1 flex-col">
      <div class="flex items-baseline justify-between gap-4">
        <h2 class="text-heading font-bold">Price table</h2>
        <button class="link text-body" onclick={() => (app.modal = { kind: "prices", provider: priceProvider })}>Edit price table</button>
      </div>
      <p class="mt-1 text-small muted">Dollars per million tokens. {checkedWord}</p>
      <table class="mt-4 w-full border-collapse tabular">
        <thead>
          <tr class="text-small muted">
            <th class="pb-3 text-left font-normal">Model</th>
            <th class="pb-3 text-right font-normal">Input</th>
            <th class="pb-3 text-right font-normal">Output</th>
            <th class="pb-3 text-right font-normal">Cache read</th>
          </tr>
        </thead>
        <tbody>
          {#each newModels as m (m.model)}
            <tr class="border-t-2 border-tile bg-signal-soft">
              <td class="h-[56px] pl-2 font-semibold">{modelName(m.model)}<span class="block text-small font-normal">New, needs prices</span></td>
              <td colspan="3" class="pr-2 text-right"><button class="link text-small" onclick={() => (app.modal = { kind: "prices", provider: priceProvider })}>Add prices</button></td>
            </tr>
          {/each}
          {#each priceRows as p (p.model)}
            <tr class="border-t-2 border-tile">
              <td class="h-[56px] font-semibold">{modelName(p.model)}</td>
              <td class="text-right">{price(p.input)}</td>
              <td class="text-right">{price(p.output)}</td>
              <td class="text-right">{price(p.cache_read)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="mt-auto pt-4 text-small muted">
        Writing to cache costs {priceRows[0] ? (cacheWrite5m(priceRows[0]) / priceRows[0].input).toFixed(2).replace(/0$/, "") : "1.25"} times the input price. When a new model shows up in your logs without a price, it's listed here in yellow until you add one.
      </p>
    </section>
  </div>
</div>

<style>
  .cost-row {
    display: grid;
    grid-template-columns: minmax(150px, 1.6fr) repeat(5, minmax(0, 1fr));
    align-items: center;
    column-gap: 12px;
    padding: 0 16px;
    border-radius: 16px;
  }
  .cost-row > :not(:first-child) {
    text-align: right;
  }
  .cost-row.text-small {
    padding-bottom: 8px;
  }
  .cost-row.border-t-2 {
    border-radius: 0;
  }
</style>
