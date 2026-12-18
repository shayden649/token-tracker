<script lang="ts" module>
  export interface Bar {
    key: string;
    value: number;
    /** Under the bar, e.g. "Mon 30". */
    label?: string;
    strong?: boolean;
    /** Yellow ring: today or now. */
    ring?: boolean;
    /** Still to come. */
    future?: boolean;
    /** Above the bar, e.g. "9.8M". */
    top?: string | null;
  }
</script>

<script lang="ts">
  // Vertical bars, one colour; taller means more.
  let {
    bars,
    radius = 8,
    gap = 12,
    futureStyle = "line",
    max: maxIn = 0,
    title = "",
  }: { bars: Bar[]; radius?: number; gap?: number; futureStyle?: "line" | "box"; max?: number; title?: string } = $props();

  const max = $derived(Math.max(maxIn, ...bars.map((b) => b.value), 1));
  const LABEL_ROOM = 30;
  const ratio = (b: Bar) => (b.value > 0 ? Math.max(b.value / max, 0.02) : 0);
</script>

<div class="flex h-full min-h-0 flex-col" role="img" aria-label={title}>
  <div class="relative min-h-[120px] flex-1">
    <div class="absolute inset-0 flex items-end" style:gap="{gap}px">
      {#each bars as b (b.key)}
        <div class="relative h-full min-w-0 flex-1" title={b.top ?? undefined}>
          {#if b.future}
            {#if futureStyle === "box"}
              <div
                class="absolute inset-x-0 bottom-0 border-2 border-dashed border-track"
                style:height="calc((100% - {LABEL_ROOM}px) * 0.55)"
                style:border-radius="{radius}px"
              ></div>
              {#if b.top}<span class="absolute inset-x-0 text-center text-small muted" style:bottom="calc((100% - {LABEL_ROOM}px) * 0.55 + 6px)">{b.top}</span>{/if}
            {:else}
              <div class="absolute inset-x-0 bottom-[1px] border-t-2 border-dashed border-track"></div>
            {/if}
          {:else if b.value <= 0}
            <div class="absolute inset-x-0 bottom-0 h-[6px] bg-track" style:border-radius="{Math.min(radius, 3)}px"></div>
          {:else}
            <div
              class="absolute inset-x-0 bottom-0 bg-accent"
              class:ring={b.ring}
              style:height="calc((100% - {LABEL_ROOM}px) * {ratio(b)})"
              style:border-radius="{radius}px"
            ></div>
            {#if b.top}
              <span
                class="absolute left-1/2 -translate-x-1/2 text-small font-semibold whitespace-nowrap tabular"
                style:bottom="calc((100% - {LABEL_ROOM}px) * {ratio(b)} + {b.ring ? 10 : 7}px)">{b.top}</span
              >
            {/if}
          {/if}
          {#if b.ring && (b.future || b.value <= 0)}
            <div class="ring absolute inset-x-0 bottom-0 h-[6px]" style:border-radius="{radius}px"></div>
          {/if}
        </div>
      {/each}
    </div>
  </div>
  <div class="mt-[10px] flex" style:gap="{gap}px">
    {#each bars as b (b.key)}
      <span class="min-w-0 flex-1 overflow-visible text-center text-small whitespace-nowrap" class:font-semibold={b.strong} class:muted={!b.strong}>{b.label ?? ""}</span>
    {/each}
  </div>
</div>

<style>
  .ring {
    outline: 3px solid var(--color-signal);
    outline-offset: 3px;
  }
</style>
