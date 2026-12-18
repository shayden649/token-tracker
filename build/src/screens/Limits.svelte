<script lang="ts">
  // Limits: every plan limit with what's used, a pace line and when it is back
  // to full; the next reset; how much of the weekly limit each day used.
  import { app } from "../lib/app.svelte.ts";
  import { api } from "../lib/api.ts";
  import { pace, weeklyShareByDay } from "../lib/data.ts";
  import { sameDay, startOfDay } from "../lib/dates.ts";
  import { clock, dayMonth, dayShort, duration, pct } from "../lib/format.ts";
  import { isWeekly, partOfDay, resetPhrase, resetsEvery, when, windowWord } from "../lib/limits.ts";
  import type { LimitReading } from "../lib/types.ts";
  import Meter from "../components/Meter.svelte";
  import Message from "../components/Message.svelte";
  import Bars, { type Bar } from "../components/Bars.svelte";

  const groups = $derived(
    app.shownProviders.map((p) => ({
      provider: p,
      readings: app.snap?.limits[p.id]?.readings ?? [],
      source: app.snap?.sources[`${p.id}:limits`],
    })),
  );
  const first = $derived(groups.find((g) => g.readings.length) ?? groups[0]);
  const title = $derived(groups.length === 1 ? `${groups[0].provider.name} limits right now` : "Limits right now");

  /** "11:40 pm" today, "Wed 9 Dec, 9:00 am" later. */
  function resetAt(ms: number) {
    const d = new Date(ms);
    return sameDay(d, new Date(app.now)) ? clock(d) : `${dayShort(d)} ${dayMonth(d)}, ${clock(d)}`;
  }
  /** "11:40 pm" today, "Wed 9:00 am" later. */
  function shortAt(ms: number) {
    const d = new Date(ms);
    return sameDay(d, new Date(app.now)) ? clock(d) : `${dayShort(d)} ${clock(d)}`;
  }

  const ahead = $derived.by(() => {
    for (const g of groups)
      for (const l of g.readings) {
        const p = pace(l, app.now);
        if (p.ahead && p.runsOutAt && l.resets_at) return { l, p, provider: g.provider.name };
      }
    return null;
  });

  // ----- the dark card -----
  const upcoming = $derived(
    (first?.readings ?? [])
      .filter((l) => l.resets_at && l.used_pct > 0)
      .sort((a, b) => (a.resets_at ?? 0) - (b.resets_at ?? 0)),
  );
  const next = $derived(upcoming[0] ?? null);
  const rest = $derived(upcoming.slice(1));
  const restLine = $derived.by(() => {
    if (!rest.length) return "";
    const weekly = rest.filter(isWeekly);
    if (weekly.length > 1 && weekly.every((l) => l.resets_at === weekly[0].resets_at)) {
      const n = weekly.length === 2 ? "Both" : "All";
      return `${n} weekly limits are back to full in ${duration(weekly[0].resets_at! * 1000 - app.now)}.`;
    }
    const l = rest[0];
    return `${l.name} is back to full in ${duration(l.resets_at! * 1000 - app.now)}.`;
  });

  // ----- weekly limit, day by day -----
  const weekly = $derived<LimitReading | null>((first?.readings ?? []).find(isWeekly) ?? null);
  const shares = $derived(weekly && first ? weeklyShareByDay(weekly, app.rows, app.prices, first.provider.id) : []);
  const bars = $derived.by<Bar[]>(() =>
    shares.map((s) => {
      const today = sameDay(s.day, app.today);
      const future = s.day > app.today;
      return {
        key: String(s.day.getTime()),
        value: s.pct,
        label: today ? "Today" : future ? dayMonth(s.day) : dayShort(s.day),
        strong: today,
        ring: today,
        future,
        top: future ? dayShort(s.day) : s.pct >= 0.5 ? pct(s.pct) : null,
      };
    }),
  );
  const weeklyLine = $derived.by(() => {
    if (!weekly?.resets_at) return "";
    const left = Math.max(0, 100 - weekly.used_pct);
    const reset = weekly.resets_at * 1000;
    // "until 11:00 pm today", "until tomorrow at 9:00 am", "until Wed 9 Dec at 9:00 am"
    const until = sameDay(new Date(reset), app.today) ? `${when(reset, app.now)} today` : when(reset, app.now);
    const head = `${pct(left)} has to last until ${until}.`;
    const todayShare = shares.find((s) => sameDay(s.day, app.today))?.pct ?? 0;
    if (todayShare < 0.5 || left <= 0) return head;
    const outAt = startOfDay(new Date(app.now)).getTime() + 86400000 * (1 + left / todayShare);
    if (outAt >= reset) return `${head} At today's ${pct(todayShare)} a day, that's enough.`;
    return `${head} At today's ${pct(todayShare)} a day, it runs out ${partOfDay(outAt, app.now)}.`;
  });
  const weeklyMax = $derived(Math.max(10, ...shares.map((s) => s.pct)) * 1.15);

  async function checkNow() {
    await api.runJob("limits");
    app.say("Checking limits now.");
    app.soon(1500);
  }
</script>

<div class="grid gap-5 wide:min-h-full wide:grid-cols-[minmax(0,836fr)_minmax(0,440fr)]">
  <section class="card flex min-w-0 flex-col">
    <h2 class="text-title font-bold tracking-tight">{title}</h2>
    <p class="mt-[6px] text-body muted">The bar is what you've used. The line is how much of the time window has gone.</p>

    {#if ahead}
      <div class="mt-5">
        <Message title="The {windowWord(ahead.l) === 'week' ? 'weekly' : windowWord(ahead.l)} limit is ahead of pace">
          At this rate it runs out {partOfDay(ahead.p.runsOutAt!, app.now)}, before it resets {resetPhrase(ahead.l.resets_at! * 1000, app.now)}.
        </Message>
      </div>
    {/if}

    <div class="mt-5 flex flex-1 flex-col gap-[18px]">
      {#each groups as g (g.provider.id)}
        {#if groups.length > 1}<h3 class="text-heading font-bold">{g.provider.name}</h3>{/if}
        {#if g.readings.length === 0}
          {#if g.source?.state === "error"}
            <Message tone="error" title="Couldn't read {g.provider.name}'s limits">
              {g.source.message ?? "Something went wrong."}
              {#if g.source.error_kind === "NeedsSignIn"}Open Claude Code and sign in again, then press Check now.{/if}
            </Message>
          {:else}
            <p class="rounded-week bg-tile p-6 muted">Checking {g.provider.name}'s limits. They show up here in a few seconds.</p>
          {/if}
        {/if}
        {#each g.readings as l (l.id)}
          {@const p = pace(l, app.now)}
          <article class="rounded-week bg-tile px-[22px] pt-[18px] pb-[16px]">
            <div class="flex items-start justify-between gap-4">
              <div class="min-w-0">
                <h3 class="text-heading font-bold">{l.name}</h3>
                <p class="mt-1 text-small muted">{resetsEvery(l)}</p>
              </div>
              <p class="flex shrink-0 items-baseline gap-2">
                <span class="text-figure font-bold tracking-tight tabular">{pct(p.leftPct)}</span>
                <span class="text-body muted">left</span>
              </p>
            </div>
            <div class="mt-3">
              <Meter value={p.usedPct} height={28} signal={p.ahead} pace={p.elapsedPct} label="{l.name}: {pct(p.usedPct)} used" />
            </div>
            <div class="mt-[14px] flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-small">
              <p class="muted">
                Used {pct(p.usedPct)}{#if p.elapsedPct !== null}&nbsp;with {pct(p.elapsedPct)} of the {windowWord(l)} gone{/if}.
                {#if p.usedPct >= 100}Used up.{:else if p.ahead}A little ahead of pace.{:else if p.elapsedPct !== null && p.usedPct < p.elapsedPct - 15}Plenty left.{:else}On pace.{/if}
              </p>
              {#if l.resets_at}
                <p class="font-semibold">{l.used_pct > 0 ? `Back to full ${resetAt(l.resets_at * 1000)}` : "Full"}</p>
              {/if}
            </div>
          </article>
        {/each}
      {/each}
    </div>

    <div class="mt-5 flex items-end justify-between gap-6">
      <p class="max-w-[680px] text-small muted">
        Read from your {first?.provider.name ?? "provider"} account every 5 minutes. {first?.provider.name ?? "It"} has no official limits feed, so these can be a few minutes
        behind.
      </p>
      <button class="link shrink-0 text-body" onclick={checkNow}>Check now</button>
    </div>
  </section>

  <div class="flex min-w-0 flex-col gap-5">
    <section class="dark-card">
      <h2 class="text-label font-semibold text-on-dark-muted">Next back to full</h2>
      {#if next}
        <p class="mt-3 flex flex-wrap items-baseline gap-x-3">
          <span class="text-figure font-bold tracking-tight tabular">{shortAt(next.resets_at! * 1000)}</span>
          <span class="text-body text-on-dark-muted">in {duration(next.resets_at! * 1000 - app.now)}</span>
        </p>
        <p class="mt-1 font-semibold">{next.name}</p>
        {#if rest.length}
          <div class="mt-4 border-t-2 border-track-dark pt-4">
            <ul class="flex flex-col gap-[10px]">
              {#each rest as l (l.id)}
                <li class="flex justify-between gap-4 font-semibold"><span>{l.name}</span><span class="tabular">{shortAt(l.resets_at! * 1000)}</span></li>
              {/each}
            </ul>
            <p class="mt-3 text-small text-on-dark-muted">{restLine}</p>
          </div>
        {/if}
      {:else if first?.readings.length}
        <p class="mt-3 text-figure font-bold tracking-tight">All full</p>
        <p class="mt-1 text-on-dark-muted">Nothing used in any limit right now.</p>
      {:else}
        <p class="mt-3 text-on-dark-muted">Shown once limits are read.</p>
      {/if}
    </section>

    <section class="card flex min-h-[360px] flex-1 flex-col">
      <h2 class="text-heading font-bold">Weekly limit, day by day</h2>
      <p class="mt-1 text-small muted">How much of the week's limit each day used</p>
      {#if bars.length}
        <div class="mt-4 min-h-[220px] flex-1">
          <Bars {bars} radius={8} gap={10} futureStyle="box" max={weeklyMax} title="Share of the weekly limit used each day" />
        </div>
        <p class="mt-4 text-small muted">{weeklyLine}</p>
      {:else}
        <p class="mt-6 muted">Shown once the weekly limit is read.</p>
      {/if}
    </section>
  </div>
</div>
