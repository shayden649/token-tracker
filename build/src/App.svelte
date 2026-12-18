<script lang="ts">
  // The frame every screen shares: top bar, filter chips, the screen, then the
  // dock and sync line. Popups and the toast sit on top.
  import { onMount } from "svelte";
  import { app } from "./lib/app.svelte.ts";
  import { groupBy, inSpan } from "./lib/data.ts";
  import { ago } from "./lib/format.ts";
  import TopBar from "./components/TopBar.svelte";
  import Filters from "./components/Filters.svelte";
  import Dock from "./components/Dock.svelte";
  import Home from "./screens/Home.svelte";
  import Limits from "./screens/Limits.svelte";
  import Usage from "./screens/Usage.svelte";
  import Cost from "./screens/Cost.svelte";
  import Providers from "./screens/Providers.svelte";
  import Settings from "./screens/Settings.svelte";
  import FirstRun from "./screens/FirstRun.svelte";
  import DatePicker from "./popups/DatePicker.svelte";
  import PriceEditor from "./popups/PriceEditor.svelte";
  import AddProvider from "./popups/AddProvider.svelte";
  import Confirm from "./popups/Confirm.svelte";

  onMount(() => {
    app.start();
  });

  // Load rows whenever the dates on screen move outside what is loaded.
  $effect(() => {
    if (!app.snap) return;
    void app.range.start;
    void app.calendar.start;
    void app.today;
    app.ensureRows();
  });

  const firstRun = $derived(!!app.snap && !app.snap.settings.first_run_done);

  /** The provider with the most tokens in the range on screen. */
  const mostUsed = $derived.by(() => {
    const top = groupBy(inSpan(app.filtered, app.range.start, app.range.end), app.prices, (r) => r.provider)[0];
    return top ? app.providerName(top.key) : "";
  });

  const limitsChecked = $derived.by(() => {
    const times = Object.values(app.snap?.limits ?? {})
      .map((l) => l.checked_at)
      .filter((t): t is number => !!t);
    return times.length ? Math.max(...times) : null;
  });

  const providerCount = $derived.by(() => {
    const on = (app.snap?.providers ?? []).filter((p) => p.enabled).length;
    const planned = app.snap?.planned.length ?? 0;
    return `${on} ${on === 1 ? "provider" : "providers"} on, ${planned} planned`;
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && app.modal) {
      app.modal = null;
      e.preventDefault();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="frame flex min-h-screen flex-col gap-[14px] px-4 pt-4 pb-5 wide:h-screen wide:px-8 wide:pt-5 wide:pb-5" inert={!!app.modal}>
  {#if !app.snap}
    <TopBar />
    <main class="grid flex-1 place-items-center">
      {#if app.loadError}
        <div class="card max-w-[520px]">
          <h2 class="text-heading font-bold">Token Tracker could not start</h2>
          <p class="mt-2 muted">{app.loadError}</p>
          <button class="btn btn-primary mt-5" onclick={() => app.reload()}>Try again</button>
        </div>
      {:else}
        <p class="muted" aria-live="polite">Loading your usage</p>
      {/if}
    </main>
  {:else if firstRun}
    <TopBar>
      {#snippet right()}
        {app.snap?.keys.sync_host
          ? "Your usage syncs with your other computer. Keys stay on this one."
          : "Everything stays on this computer until you turn on sync."}
      {/snippet}
    </TopBar>
    <main class="min-h-0 flex-1 wide:overflow-y-auto"><FirstRun /></main>
    <Dock locked />
  {:else}
    <TopBar>
      {#snippet right()}
        {#if app.screen === "limits"}
          <span class="inline-flex items-center gap-2">
            <span class="h-[8px] w-[8px] shrink-0 rounded-full bg-accent"></span>
            Checked {ago(limitsChecked, app.now)}. Limits are per account, so computers don't matter here.
          </span>
        {:else if app.screen === "providers"}
          {providerCount}
        {:else}
          Changes save as you make them
        {/if}
      {/snippet}
    </TopBar>

    {#if app.screen === "home" || app.screen === "usage" || app.screen === "cost"}
      <Filters />
    {:else if app.screen === "limits"}
      <Filters computers={false} />
    {/if}

    <main class="min-h-0 flex-1 wide:overflow-y-auto">
      {#if app.screen === "home"}
        <Home />
      {:else if app.screen === "limits"}
        <Limits />
      {:else if app.screen === "usage"}
        <Usage />
      {:else if app.screen === "cost"}
        <Cost />
      {:else if app.screen === "providers"}
        <Providers />
      {:else}
        <Settings />
      {/if}
    </main>

    <Dock {mostUsed} />
  {/if}
</div>

{#if app.modal?.kind === "dates"}
  <DatePicker />
{:else if app.modal?.kind === "prices"}
  <PriceEditor provider={app.modal.provider} />
{:else if app.modal?.kind === "add-provider"}
  <AddProvider id={app.modal.id} />
{:else if app.modal?.kind === "confirm"}
  <Confirm modal={app.modal} />
{/if}

{#if app.toast}
  <div
    class="fixed bottom-[110px] left-1/2 z-50 max-w-[560px] -translate-x-1/2 rounded-pill px-6 py-3 text-center font-semibold text-on-dark shadow-lg"
    class:bg-ink={!app.toast.error}
    class:bg-error={app.toast.error}
    role="status"
    aria-live="polite"
  >
    {app.toast.text}
  </div>
{/if}
