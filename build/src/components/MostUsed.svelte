<script lang="ts">
  // The dark card on Usage: which provider was used most in the range.
  import { app } from "../lib/app.svelte.ts";
  import { applyFilter, groupBy, inSpan } from "../lib/data.ts";
  import { tokens } from "../lib/format.ts";
  import { orList } from "../lib/view.ts";
  import Meter from "./Meter.svelte";

  let { heading }: { heading: string } = $props();

  const ranked = $derived(
    groupBy(
      inSpan(applyFilter(app.rows, { provider: "all", computer: app.computerShown }, app.enabled), app.range.start, app.range.end),
      app.prices,
      (r) => r.provider,
    ),
  );
  const all = $derived(ranked.reduce((a, g) => a + g.t.tokens, 0));
  const top = $derived(ranked[0]);
  const planned = $derived((app.snap?.planned ?? []).map((p) => p.name.split(" ")[0]));
</script>

<section class="dark-card">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="text-label font-semibold text-on-dark-muted">{heading}</h2>
    <span class="shrink-0 text-small whitespace-nowrap text-on-dark-muted">Sorted by tokens</span>
  </div>

  {#if top}
    <p class="mt-3 flex flex-wrap items-baseline gap-x-3">
      <span class="text-figure font-bold tracking-tight">{app.providerName(top.key)}</span>
      <span class="text-body text-on-dark-muted">
        {ranked.length === 1 ? `all ${tokens(all)} tokens` : `${tokens(top.t.tokens)} of ${tokens(all)} tokens`}
      </span>
    </p>
    <ol class="mt-3 flex flex-col gap-3">
      {#each ranked as g, i (g.key)}
        <li>
          <div class="flex justify-between gap-3 font-semibold tabular">
            <span>{i + 1}. {app.providerName(g.key)}</span><span>{tokens(g.t.tokens)}</span>
          </div>
          <div class="mt-[6px]"><Meter value={(g.t.tokens / Math.max(1, top.t.tokens)) * 100} height={10} dark label="{app.providerName(g.key)} tokens" /></div>
        </li>
      {/each}
    </ol>
  {:else}
    <p class="mt-3 text-figure font-bold tracking-tight">Nothing yet</p>
    <p class="mt-1 text-on-dark-muted">No tokens used on these dates.</p>
  {/if}

  {#if planned.length}
    <div class="mt-4 flex items-center gap-4 rounded-tile border-2 border-dashed border-track-dark px-4 py-3">
      <p class="min-w-0 flex-1 text-small font-medium text-on-dark-muted">Add {orList(planned)} to compare them here.</p>
      <button class="btn btn-ghost-light btn-sm !min-h-[40px]" onclick={() => (app.modal = { kind: "add-provider", id: null })}>Add provider</button>
    </div>
  {/if}
</section>
