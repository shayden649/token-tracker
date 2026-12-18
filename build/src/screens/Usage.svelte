<script lang="ts">
  // Usage: tokens per day (or hour) for the range, split by model, computer or
  // tool; the most-used provider; the kinds of tokens.
  import { app, type SplitBy } from "../lib/app.svelte.ts";
  import { groupBy, inSpan, totals } from "../lib/data.ts";
  import { compare, series } from "../lib/chart.ts";
  import { modelName, tokens } from "../lib/format.ts";
  import { rangeWords } from "../lib/words.ts";
  import { barStyle, busiest, soFar, titled } from "../lib/view.ts";
  import Bars from "../components/Bars.svelte";
  import Meter from "../components/Meter.svelte";
  import MostUsed from "../components/MostUsed.svelte";
  import Kinds from "../components/Kinds.svelte";

  const words = $derived(rangeWords(app.range, app.today, app.weekStart));
  const rows = $derived(inSpan(app.filtered, app.range.start, app.range.end));
  // While the range is still going, compare with the same stretch of the one before.
  const before = $derived.by(() => {
    if (!words.current) return inSpan(app.filtered, app.previous.start, app.previous.end);
    const gone = app.now - app.range.start.getTime();
    return inSpan(app.filtered, app.previous.start, new Date(Math.min(app.previous.end.getTime(), app.previous.start.getTime() + gone)));
  });
  const sum = $derived(totals(rows, app.prices));
  const prevSum = $derived(totals(before, app.prices));
  const chart = $derived(series(app.range, rows, app.prices, { metric: "tokens", format: tokens, now: new Date(app.now), weekLabels: "dayDate", labelNow: true }));
  const style = $derived(barStyle(chart.bars.length));

  const caption = $derived(
    [soFar(app.range, new Date(app.now)), app.range.kind === "day" ? "" : compare(sum.tokens, prevSum.tokens, words.current ? `${words.before} by this point` : words.before), busiest(chart, words, "busiest")]
      .filter(Boolean)
      .map((s) => (s.endsWith(".") ? s : `${s}.`))
      .join(" "),
  );

  const splits: { id: SplitBy; name: string }[] = [
    { id: "model", name: "Model" },
    { id: "computer", name: "Computer" },
    { id: "tool", name: "Tool" },
  ];
  const groups = $derived.by(() => {
    const key =
      app.splitBy === "model"
        ? (r: (typeof rows)[number]) => `${r.provider}|${r.model}`
        : app.splitBy === "computer"
          ? (r: (typeof rows)[number]) => r.machine
          : (r: (typeof rows)[number]) => r.source;
    const g = groupBy(rows, app.prices, key);
    if (g.length <= 4) return g.map((x) => ({ key: x.key, n: x.t.tokens }));
    const rest = g.slice(3).reduce((a, x) => a + x.t.tokens, 0);
    return [...g.slice(0, 3).map((x) => ({ key: x.key, n: x.t.tokens })), { key: "__other", n: rest }];
  });
  const groupTop = $derived(Math.max(1, ...groups.map((g) => g.n)));
  function groupName(key: string): string {
    if (key === "__other") return "Others";
    if (app.splitBy === "model") {
      const [p, m] = key.split("|");
      return app.shownProviders.length > 1 ? `${modelName(m)} (${app.providerName(p)})` : modelName(m);
    }
    if (app.splitBy === "computer") return app.machineName(key);
    return key;
  }
</script>

<div class="grid gap-5 wide:min-h-full wide:grid-cols-[minmax(0,836fr)_minmax(0,440fr)]">
  <section class="card flex min-w-0 flex-col">
    <div class="flex items-start justify-between gap-6">
      <div class="min-w-0">
        <h2 class="text-title font-bold tracking-tight">{titled("Tokens", words)}</h2>
        <p class="mt-[6px] text-body muted">{caption || "No tokens used on these dates."}</p>
      </div>
      <p class="flex shrink-0 items-baseline gap-2">
        <span class="text-figure font-bold tracking-tight tabular">{tokens(sum.tokens)}</span>
        <span class="text-body muted">{words.current ? "so far" : "total"}</span>
      </p>
    </div>

    <div class="mt-6 h-[300px] wide:h-auto wide:min-h-[260px] wide:flex-1">
      <Bars bars={chart.bars} gap={style.gap} radius={style.radius} title="Tokens per {chart.hourly ? 'hour' : 'day'}" />
    </div>

    <div class="mt-5 rounded-week bg-tile px-5 pt-4 pb-5">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h3 class="text-label font-semibold">Split by {app.splitBy === "tool" ? "tool" : app.splitBy}</h3>
        <div class="flex rounded-pill bg-surface p-[4px]" role="group" aria-label="Split by">
          {#each splits as s (s.id)}
            <button
              class="min-h-[36px] rounded-pill px-4 text-small"
              class:chip-on={app.splitBy === s.id}
              aria-pressed={app.splitBy === s.id}
              onclick={() => (app.splitBy = s.id)}>{s.name}</button
            >
          {/each}
        </div>
      </div>
      {#if groups.length}
        <ul class="mt-3 grid gap-x-5 gap-y-3" style:grid-template-columns="repeat({Math.max(3, groups.length)}, minmax(0, 1fr))">
          {#each groups as g (g.key)}
            <li class="min-w-0">
              <div class="flex justify-between gap-2 tabular">
                <span class="truncate font-semibold">{groupName(g.key)}</span><span class="text-small">{tokens(g.n)}</span>
              </div>
              <div class="mt-[6px]"><Meter value={(g.n / groupTop) * 100} height={10} label="{groupName(g.key)}: {tokens(g.n)}" /></div>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="mt-3 text-small muted">Nothing to split on these dates.</p>
      {/if}
    </div>
  </section>

  <div class="flex min-w-0 flex-col gap-5">
    <MostUsed heading="Most used {words.phrase}" />
    <Kinds kinds={sum.kinds} />
  </div>
</div>
