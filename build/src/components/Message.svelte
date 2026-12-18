<script lang="ts">
  // A tinted box with a coloured left edge: a bold line saying what happened
  // and a second line saying what to do.
  import type { Snippet } from "svelte";
  let { tone = "signal", title, children, actions }: { tone?: "signal" | "error"; title: string; children?: Snippet; actions?: Snippet } = $props();
</script>

<div
  class="flex items-center gap-4 rounded-tile border-l-4 px-5 py-3"
  style:background={tone === "error" ? "var(--color-error-soft)" : "var(--color-signal-soft)"}
  style:border-color={tone === "error" ? "var(--color-error)" : "var(--color-signal)"}
  role={tone === "error" ? "alert" : "status"}
>
  <div class="min-w-0 flex-1">
    <p class="text-label font-semibold" class:text-error={tone === "error"}>{title}</p>
    {#if children}<p class="mt-0.5 text-small">{@render children()}</p>{/if}
  </div>
  {#if actions}<div class="flex shrink-0 gap-2">{@render actions()}</div>{/if}
</div>
