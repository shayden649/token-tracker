<script lang="ts">
  // Providers: each built provider with its data sources and their status,
  // and the planned ones marked "Not built yet".
  import { app } from "../lib/app.svelte.ts";
  import { api, errorText } from "../lib/api.ts";
  import { applyFilter, inSpan, pace, totals, unpricedModels } from "../lib/data.ts";
  import { rangeFor } from "../lib/dates.ts";
  import { ago, dayMonth, money, pct, tokens } from "../lib/format.ts";
  import type { ProviderView, SourceDef, SourceStatus } from "../lib/types.ts";
  import Status from "../components/Status.svelte";

  const built = $derived(app.snap?.providers ?? []);
  const planned = $derived(app.snap?.planned ?? []);
  const week = $derived(rangeFor("week", app.today, app.weekStart));

  function stats(p: ProviderView) {
    const rows = inSpan(applyFilter(app.rows, { provider: p.id, computer: "both" }, new Set([p.id])), week.start, week.end);
    const t = totals(rows, app.prices);
    const readings = app.snap?.limits[p.id]?.readings ?? [];
    const closest = readings.map((l) => pace(l, app.now).leftPct).sort((a, b) => a - b)[0];
    return { tokens: t.tokens, cost: t.cost, closest };
  }

  function since(p: ProviderView): string {
    const plan = app.snap?.settings.plan_name ?? "";
    const first = app.snap?.earliest_hour;
    const planWord = p.id === "claude" && plan ? `${plan.split(" ")[0]} plan.` : `${p.plan_family}.`;
    return first ? `${planWord} Usage since ${dayMonth(new Date(first * 1000))}.` : planWord;
  }

  function sourceStatus(p: ProviderView, s: SourceDef): SourceStatus | undefined {
    return app.snap?.sources[`${p.id}:${s.id}`];
  }

  function sourceLine(p: ProviderView, s: SourceDef): string {
    if (s.id === "prices") {
      const table = app.snap?.prices.find((t) => t.provider === p.id);
      const n = table?.models.length ?? 0;
      const checked = table ? (table.edited ? " Edited by you." : ` Checked against ${p.id === "claude" ? "Anthropic" : p.name}'s price page on ${table.checked}.`) : "";
      return `${n} models priced.${checked}`;
    }
    const st = sourceStatus(p, s);
    if (st?.state === "error" && st.message) return st.message;
    if (st?.state === "needs_key") return `${s.description} Add the key in Settings.`;
    if (st?.state === "waiting" && st.message) return st.message;
    const read = st?.last_ok ? ` Read ${ago(st.last_ok, app.now)}.` : "";
    return `${s.description}${read}`;
  }

  function overall(p: ProviderView): SourceStatus {
    if (!p.enabled) return { state: "off", message: null, error_kind: null, last_ok: null, last_try: null };
    const list = p.sources.map((s) => sourceStatus(p, s)).filter((s): s is SourceStatus => !!s);
    if (list.some((s) => s.state === "error")) return { state: "error", message: null, error_kind: null, last_ok: null, last_try: null };
    if (list.some((s) => s.state === "reading")) return { state: "reading", message: null, error_kind: null, last_ok: null, last_try: null };
    if (list.some((s) => s.state === "working")) return { state: "working", message: null, error_kind: null, last_ok: null, last_try: null };
    return { state: "waiting", message: null, error_kind: null, last_ok: null, last_try: null };
  }

  const pricesOk = (p: ProviderView) => unpricedModels(app.rows.filter((r) => r.provider === p.id), app.prices).length === 0;

  async function checkConnections() {
    await api.runJob("everything");
    app.say("Checking every source now.");
    app.soon(1500);
  }

  function turnOff(p: ProviderView) {
    app.modal = {
      kind: "confirm",
      title: `Turn off ${p.name}?`,
      body: `${p.name} disappears from every screen and stops being read. Its usage stays saved, so turning it back on shows everything again.`,
      action: `Turn off ${p.name}`,
      danger: true,
      run: async () => {
        app.apply(await api.setProviderEnabled(p.id, false));
        if (app.provider === p.id) app.provider = "all";
        app.say(`${p.name} is off.`);
      },
    };
  }

  async function turnOn(p: ProviderView) {
    try {
      app.apply(await api.setProviderEnabled(p.id, true));
      app.say(`${p.name} is on.`);
    } catch (e) {
      app.say(errorText(e), true);
    }
  }
</script>

<div class="grid gap-5 wide:min-h-full wide:grid-cols-[minmax(0,836fr)_minmax(0,440fr)]">
  <section class="card flex min-w-0 flex-col">
    <h2 class="text-title font-bold tracking-tight">Providers</h2>
    <p class="mt-[6px] text-body muted">Each AI service plugs in the same way: its limits, its usage and its prices.</p>

    {#each built as p (p.id)}
      {@const s = stats(p)}
      <article class="mt-5 rounded-week bg-tile p-[22px]" class:opacity-80={!p.enabled}>
        <header class="flex items-center gap-4">
          <span class="grid h-[52px] w-[52px] shrink-0 place-items-center rounded-[14px] bg-ink text-label font-bold text-on-dark">{p.monogram}</span>
          <div class="min-w-0 flex-1">
            <h3 class="text-heading font-bold">{p.name}</h3>
            <p class="text-small muted">{p.enabled ? since(p) : "Off. Its usage stays saved."}</p>
          </div>
          <Status status={overall(p)} pill />
        </header>

        {#if p.enabled}
          <div class="mt-4 grid grid-cols-3 gap-3">
            <div class="stat"><p class="text-small muted">Tokens this week</p><p class="stat-n">{tokens(s.tokens)}</p></div>
            <div class="stat"><p class="text-small muted">At API prices</p><p class="stat-n">{money(s.cost)}</p></div>
            <div class="stat">
              <p class="text-small muted">Closest limit</p>
              <p class="stat-n">{s.closest === undefined ? "Not read yet" : `${pct(s.closest)} left`}</p>
            </div>
          </div>

          <h4 class="mt-5 text-label font-semibold">Where the numbers come from</h4>
          <ul class="mt-3 flex flex-col gap-[10px]">
            {#each p.sources as src (src.id)}
              {@const st = sourceStatus(p, src)}
              <li class="grid grid-cols-[minmax(0,1fr)_140px_120px] items-center gap-4 rounded-tile bg-surface px-[18px] py-[14px]">
                <div class="min-w-0">
                  <p class="font-semibold">{src.name}</p>
                  <p class="text-small muted" class:text-error={st?.state === "error"}>{sourceLine(p, src)}</p>
                </div>
                <span class="text-small font-semibold">{src.kind}</span>
                {#if src.id === "prices"}
                  <span class="inline-flex items-center gap-2 text-small font-semibold whitespace-nowrap">
                    <span class="h-[9px] w-[9px] rounded-full" style:background={pricesOk(p) ? "var(--color-accent)" : "var(--color-signal)"}></span>
                    {pricesOk(p) ? "Up to date" : "Needs prices"}
                  </span>
                {:else}
                  <Status status={st} />
                {/if}
              </li>
            {/each}
          </ul>

          <div class="mt-5 flex flex-wrap gap-3">
            <button class="btn btn-primary" onclick={checkConnections}>Check connections</button>
            <button class="btn" onclick={() => (app.modal = { kind: "prices", provider: p.id })}>Edit price table</button>
            <button class="btn btn-danger" onclick={() => turnOff(p)}>Turn off {p.name}</button>
          </div>
        {:else}
          <div class="mt-5 flex flex-wrap gap-3">
            <button class="btn btn-primary" onclick={() => turnOn(p)}>Turn on {p.name}</button>
          </div>
        {/if}
      </article>
    {/each}
  </section>

  <section class="card flex min-w-0 flex-col">
    <h2 class="text-heading font-bold">Add a provider</h2>
    <p class="mt-1 text-small muted">These are planned but not built yet. Each one will appear in the filters once it's on.</p>
    <ul class="mt-4 flex flex-col gap-[14px]">
      {#each planned as p (p.id)}
        <li>
          <button
            class="flex w-full items-center gap-[14px] rounded-tile border-2 border-dashed border-track px-4 py-[14px] text-left hover:bg-tile"
            onclick={() => (app.modal = { kind: "add-provider", id: p.id })}
          >
            <span class="grid h-[44px] w-[44px] shrink-0 place-items-center rounded-[12px] bg-tile font-bold text-ink-muted">{p.monogram}</span>
            <span class="min-w-0 flex-1">
              <span class="block font-semibold">{p.name}</span>
              <span class="block text-small muted">{p.summary}</span>
            </span>
            <span class="text-small muted">Not built yet</span>
          </button>
        </li>
      {/each}
    </ul>
    <p class="mt-auto pt-6 text-small muted">
      A provider needs three things: where its limits come from, where its usage comes from, and a price table. Nothing else in the app changes.
    </p>
  </section>
</div>

<style>
  .stat {
    border: 2px solid var(--color-track);
    border-radius: 16px;
    padding: 12px 16px;
  }
  .stat-n {
    margin-top: 4px;
    font-size: var(--text-heading);
    font-weight: 700;
    line-height: 1.25;
    font-variant-numeric: tabular-nums;
  }
</style>
