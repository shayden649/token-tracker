<script lang="ts">
  // "Claude limits today" on Home: each limit's meter and when it is back to full.
  import { app } from "../lib/app.svelte.ts";
  import { pace } from "../lib/data.ts";
  import { pct } from "../lib/format.ts";
  import { backToFull, paceWord } from "../lib/limits.ts";
  import Meter from "./Meter.svelte";

  const groups = $derived(
    app.shownProviders.map((p) => ({
      provider: p,
      readings: app.snap?.limits[p.id]?.readings ?? [],
      source: app.snap?.sources[`${p.id}:limits`],
    })),
  );
  const title = $derived(groups.length === 1 ? `${groups[0].provider.name} limits today` : "Limits today");
</script>

<section class="card flex min-w-0 flex-col">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="text-heading font-bold">{title}</h2>
    <button class="link text-body" onclick={() => app.go("limits")}>Open limits</button>
  </div>

  {#if groups.length === 0}
    <p class="mt-4 muted">Turn on a provider to see its limits.</p>
  {/if}

  {#each groups as g (g.provider.id)}
    {#if groups.length > 1}
      <h3 class="mt-5 text-label font-bold">{g.provider.name}</h3>
    {/if}
    {#if g.readings.length === 0}
      <p class="mt-4 text-small muted">
        {#if g.source?.state === "error" && g.source.message}
          {g.source.message}
        {:else}
          Limits show up once {g.provider.name} is checked, in a few seconds.
        {/if}
      </p>
    {:else}
      <div class="mt-[12px] flex flex-col gap-[12px]">
        {#each g.readings as l (l.id)}
          {@const p = pace(l, app.now)}
          <div>
            <div class="flex items-baseline justify-between gap-3">
              <span class="font-semibold">{l.name}</span>
              <span class="text-body tabular">{pct(p.leftPct)} left</span>
            </div>
            <div class="mt-[6px]"><Meter value={p.usedPct} signal={p.ahead} label="{l.name}: {pct(p.usedPct)} used" /></div>
            <p class="mt-[6px] text-small muted">
              {backToFull(l, app.now)}{#if p.ahead}. {paceWord(p)}{:else if p.usedPct >= 100}. {paceWord(p)}{/if}
            </p>
          </div>
        {/each}
      </div>
    {/if}
  {/each}
</section>
