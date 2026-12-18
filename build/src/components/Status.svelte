<script lang="ts">
  // A dot and a word for a data source: Working, Reading, Needs a key, Not working.
  import type { SourceStatus } from "../lib/types.ts";
  let { status, pill = false, priced = true }: { status: SourceStatus | undefined; pill?: boolean; priced?: boolean } = $props();

  const view = $derived.by(() => {
    const s = status?.state ?? "waiting";
    if (!priced) return { text: "Needs prices", color: "var(--color-signal)", tone: "" };
    switch (s) {
      case "working":
        return { text: "Working", color: "var(--color-accent)", tone: "" };
      case "reading":
        return { text: "Reading", color: "var(--color-accent)", tone: "" };
      case "needs_key":
        return { text: "Needs a key", color: "var(--color-ink-muted)", tone: "muted" };
      case "off":
        return { text: "Off", color: "var(--color-ink-muted)", tone: "muted" };
      case "error":
        return { text: "Not working", color: "var(--color-error)", tone: "text-error" };
      default:
        return { text: status?.error_kind === "NotFound" ? "Nothing found yet" : "Waiting", color: "var(--color-ink-muted)", tone: "muted" };
    }
  });
</script>

<span class="inline-flex items-center gap-2 text-small font-semibold whitespace-nowrap {view.tone}" class:status-pill={pill}>
  <span class="h-[9px] w-[9px] shrink-0 rounded-full" class:animate-pulse={status?.state === "reading"} style:background={view.color}></span>
  {view.text}
</span>

<style>
  .status-pill {
    background: var(--color-surface);
    border-radius: var(--radius-pill);
    padding: 8px 14px;
  }
</style>
