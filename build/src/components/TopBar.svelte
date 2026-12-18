<script lang="ts">
  // The app name, the date stepper and the range switch. Screens without dates
  // show a short line on the right instead.
  import type { Snippet } from "svelte";
  import { app } from "../lib/app.svelte.ts";
  import { rangeLabel, spanLabel } from "../lib/dates.ts";
  import type { RangeKind } from "../lib/types.ts";

  let { right }: { right?: Snippet } = $props();

  const dated = $derived(app.screen === "home" || app.screen === "usage" || app.screen === "cost");
  const label = $derived(app.screen === "home" ? spanLabel(app.calendar.start, app.calendar.end) : rangeLabel(app.range));
  const kinds: { id: RangeKind; name: string }[] = [
    { id: "day", name: "Day" },
    { id: "week", name: "Week" },
    { id: "month", name: "Month" },
    { id: "custom", name: "Custom dates" },
  ];
</script>

<header class="flex min-h-[48px] flex-wrap items-center gap-x-6 gap-y-3">
  <h1 class="mr-auto text-brand font-bold tracking-tight">Token Tracker</h1>

  {#if dated && app.snap?.settings.first_run_done !== false}
    <div class="flex items-center gap-3">
      <button class="round" aria-label="Earlier" onclick={() => app.step(-1)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6" /></svg>
      </button>
      <span class="min-w-[150px] text-center text-body font-semibold tabular" aria-live="polite">{label}</span>
      <button class="round" aria-label="Later" disabled={!app.canStepForward} onclick={() => app.step(1)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6" /></svg>
      </button>
      <button class="ml-1 min-h-[44px] rounded-pill bg-surface px-5 font-medium disabled:opacity-40" disabled={app.atToday} onclick={() => app.jumpToToday()}>
        Jump to today
      </button>
    </div>

    <div class="ml-auto flex rounded-pill bg-surface p-[4px]" role="group" aria-label="Range">
      {#each kinds as k (k.id)}
        <button
          class="min-h-[40px] rounded-pill px-[18px]"
          class:chip-on={app.kind === k.id}
          aria-pressed={app.kind === k.id}
          onclick={() => app.setKind(k.id)}>{k.name}</button
        >
      {/each}
    </div>
  {:else if right}
    <div class="text-body muted">{@render right()}</div>
  {/if}
</header>

<style>
  .round {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 999px;
    background: var(--color-surface);
  }
  .round:disabled {
    opacity: 0.4;
  }
</style>
