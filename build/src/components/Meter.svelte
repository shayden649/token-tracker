<script lang="ts">
  // A pill meter: the filled part is what's used. On the Limits screen a thin
  // ink line shows how much of the time window has gone.
  let {
    value,
    height = 18,
    dark = false,
    signal = false,
    pace = null,
    label = "",
  }: { value: number; height?: number; dark?: boolean; signal?: boolean; pace?: number | null; label?: string } = $props();

  const pct = $derived(Math.max(0, Math.min(100, value)));
</script>

<div
  class="relative w-full rounded-pill"
  style:height="{height}px"
  style:background={dark ? "var(--color-track-dark)" : "var(--color-track)"}
  role="meter"
  aria-valuenow={Math.round(pct)}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-label={label}
>
  {#if pct > 0}
    <div
      class="absolute inset-y-0 left-0 rounded-pill"
      style:width="max({pct}%, {height}px)"
      style:background={signal ? "var(--color-signal)" : dark ? "var(--color-accent-soft)" : "var(--color-accent)"}
    ></div>
  {/if}
  {#if pace !== null}
    <div
      class="absolute w-[3px] rounded-full bg-ink"
      style:left="calc({Math.max(0, Math.min(100, pace))}% - 1.5px)"
      style:top="-6px"
      style:bottom="-6px"
      title="How much of the time window has gone"
    ></div>
  {/if}
</div>
