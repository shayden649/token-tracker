<script lang="ts">
  // The dock (main navigation) and the sync line beside it.
  import { app } from "../lib/app.svelte.ts";
  import { api } from "../lib/api.ts";
  import { ago } from "../lib/format.ts";
  import type { Screen } from "../lib/types.ts";

  let { locked = false, mostUsed = "" }: { locked?: boolean; mostUsed?: string } = $props();

  const screens: { id: Screen; name: string }[] = [
    { id: "home", name: "Home" },
    { id: "limits", name: "Limits" },
    { id: "usage", name: "Usage" },
    { id: "cost", name: "Cost" },
    { id: "providers", name: "Providers" },
    { id: "settings", name: "Settings" },
  ];

  const sync = $derived(app.snap?.sync);

  async function syncNow() {
    await api.runJob("sync");
    app.soon(300);
  }
</script>

<footer class="sticky bottom-0 z-10 -mx-4 flex flex-wrap items-center justify-center gap-x-7 gap-y-3 bg-ground px-4 py-3 wide:static wide:mx-0 wide:bg-transparent wide:p-0">
  <nav class="flex flex-wrap justify-center rounded-pill bg-surface p-[6px]" aria-label="Screens">
    {#each screens as s (s.id)}
      <button
        class="min-h-[44px] rounded-pill px-[22px] text-label"
        class:chip-on={app.screen === s.id}
        aria-current={app.screen === s.id ? "page" : undefined}
        disabled={locked && s.id !== "home"}
        onclick={() => app.go(s.id)}>{s.name}</button
      >
    {/each}
  </nav>

  <div class="flex items-center gap-4">
    {#if !sync?.configured}
      <p class="text-small muted">Sync is off. Showing this PC only.</p>
      <button class="btn" onclick={() => (locked ? (app.wantSync = true) : app.go("settings"))}>Set up sync</button>
    {:else if app.syncFailing}
      <p class="flex items-center gap-2 text-small font-medium text-error" role="alert">
        <span class="h-[8px] w-[8px] rounded-full bg-error"></span>
        Sync failed. Showing this PC only.
      </p>
      <button class="btn" disabled={sync.running} onclick={syncNow}>{sync.running ? "Trying" : "Try again"}</button>
    {:else}
      <p class="text-small muted">
        {#if sync.running}Syncing now.{:else}Synced {ago(sync.last_ok, app.now)}.{/if}
        {#if mostUsed}Most used: {mostUsed}.{/if}
      </p>
      <button class="btn" disabled={sync.running} onclick={syncNow}>Sync now</button>
    {/if}
  </div>
</footer>

<style>
  nav button:disabled {
    opacity: 0.4;
  }
</style>
