<script lang="ts">
  let { checked, label, caption = "", onchange, disabled = false }: { checked: boolean; label: string; caption?: string; onchange: (v: boolean) => void; disabled?: boolean } =
    $props();
</script>

<label class="flex items-center gap-4" class:opacity-40={disabled}>
  <span class="min-w-0 flex-1">
    <span class="block text-label font-semibold">{label}</span>
    {#if caption}<span class="block text-small muted">{caption}</span>{/if}
  </span>
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    aria-label={label}
    {disabled}
    class="relative h-[32px] w-[52px] shrink-0 rounded-pill transition-colors"
    style:background={checked ? "var(--color-ink)" : "var(--color-track)"}
    onclick={() => onchange(!checked)}
  >
    <span
      class="absolute top-[4px] h-[24px] w-[24px] rounded-full bg-surface shadow-sm transition-all"
      style:left={checked ? "24px" : "4px"}
    ></span>
  </button>
</label>
