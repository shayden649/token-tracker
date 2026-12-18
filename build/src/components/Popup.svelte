<script lang="ts">
  // A popup over the screen: a scrim behind, a white panel in front. Escape
  // (handled in App) or a click on the scrim closes it; Tab stays inside.
  import type { Snippet } from "svelte";
  import { onMount } from "svelte";

  let {
    label,
    width = 760,
    place = "center",
    onclose,
    children,
  }: { label: string; width?: number; place?: "center" | "top-right"; onclose: () => void; children: Snippet } = $props();

  let panel: HTMLDivElement;
  let before: Element | null = null;

  const focusable = () =>
    [...panel.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), select:not([disabled]), [href], [tabindex]:not([tabindex="-1"])')].filter(
      (el) => el.offsetParent !== null,
    );

  onMount(() => {
    before = document.activeElement;
    const first = panel.querySelector<HTMLElement>("[data-autofocus]") ?? focusable()[0];
    first?.focus();
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  });

  function trap(e: KeyboardEvent) {
    if (e.key !== "Tab") return;
    const list = focusable();
    if (!list.length) return;
    const first = list[0];
    const last = list[list.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      last.focus();
      e.preventDefault();
    } else if (!e.shiftKey && document.activeElement === last) {
      first.focus();
      e.preventDefault();
    }
  }
</script>

<div class="fixed inset-0 z-40 overflow-y-auto">
  <button class="scrim fixed inset-0 h-full w-full cursor-default" tabindex="-1" aria-label="Close" onclick={onclose}></button>
  <div
    class={[
      "pointer-events-none relative flex min-h-full p-4 wide:p-8",
      place === "center" ? "items-center justify-center" : "items-start justify-end wide:pt-[80px]",
    ]}
  >
    <div
      bind:this={panel}
      class="pointer-events-auto relative w-full rounded-card bg-surface shadow-[0_24px_60px_rgba(42,26,71,0.25)]"
      style:max-width="{width}px"
      role="dialog"
      aria-modal="true"
      aria-label={label}
      tabindex="-1"
      onkeydown={trap}
    >
      {@render children()}
    </div>
  </div>
</div>

<style>
  .scrim {
    background: rgba(42, 26, 71, 0.22);
    border: 0;
  }
</style>
