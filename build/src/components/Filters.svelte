<script lang="ts">
  // Filter chips: provider, then computer. When sync fails the computer chips
  // give way to a message saying what is missing.
  import { app } from "../lib/app.svelte.ts";
  import { duration } from "../lib/format.ts";

  let { computers = true }: { computers?: boolean } = $props();

  const providers = $derived((app.snap?.providers ?? []).filter((p) => p.enabled));
  const machines = $derived(app.snap?.machines ?? []);
  const missing = $derived.by(() => {
    const names = app.others.map((m) => m.name);
    const who = names.length ? `${names.join(" and ")} usage is missing.` : "Sync isn't working.";
    const since = app.snap?.sync.failing_since;
    const how = since ? `Sync has not answered for ${duration(app.now - since)}.` : "Sync has not answered.";
    return `${who} ${how}`;
  });
</script>

<div class="flex flex-wrap items-center gap-x-[18px] gap-y-3">
  <div class="flex flex-wrap gap-3" role="group" aria-label="Provider">
    <button class="chip" class:chip-on={app.provider === "all"} aria-pressed={app.provider === "all"} onclick={() => (app.provider = "all")}>All providers</button>
    {#each providers as p (p.id)}
      <button class="chip" class:chip-on={app.provider === p.id} aria-pressed={app.provider === p.id} onclick={() => (app.provider = p.id)}>{p.name}</button>
    {/each}
    <button class="chip chip-add" onclick={() => (app.modal = { kind: "add-provider", id: null })}>Add provider</button>
  </div>

  {#if computers}
    {#if app.syncFailing}
      <div class="flex min-w-0 flex-1 flex-wrap items-center gap-3">
        <p class="flex min-h-[44px] min-w-0 flex-1 items-center gap-3 rounded-pill border-2 border-error bg-error-soft px-5 font-semibold text-ink" role="alert">
          <span class="h-[10px] w-[10px] shrink-0 rounded-full bg-error"></span>
          <span class="truncate">{missing}</span>
        </p>
        <button class="chip" onclick={() => app.go("settings")}>Open sync settings</button>
      </div>
    {:else if machines.length > 1}
      <div class="flex flex-wrap gap-3" role="group" aria-label="Computer">
        <button class="chip" class:chip-on={app.computer === "both"} aria-pressed={app.computer === "both"} onclick={() => (app.computer = "both")}>
          {machines.length === 2 ? "Both computers" : "All computers"}
        </button>
        {#each machines as m (m.id)}
          <button class="chip" class:chip-on={app.computer === m.id} aria-pressed={app.computer === m.id} onclick={() => (app.computer = m.id)}>{m.name}</button>
        {/each}
      </div>
    {/if}
  {/if}
</div>
