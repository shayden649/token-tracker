<script lang="ts">
  // First run: three setup steps beside a dark card showing the log reading
  // progress and the numbers found so far.
  import { app } from "../lib/app.svelte.ts";
  import { api, errorText } from "../lib/api.ts";
  import { pace, totals } from "../lib/data.ts";
  import { fullDate, money, pct, tokens } from "../lib/format.ts";
  import type { UsageRow } from "../lib/types.ts";
  import Meter from "../components/Meter.svelte";

  const snap = $derived(app.snap!);
  const scan = $derived(snap.scan);
  const logs = $derived(snap.sources["claude:logs"]);
  const found = $derived(snap.local_earliest_hour !== null);
  const step1Done = $derived(found || scan.first_done);
  const fromDate = $derived(snap.local_earliest_hour ? fullDate(new Date(snap.local_earliest_hour * 1000)) : "");

  // Step 2: the admin key.
  let key = $state("");
  let keyBusy = $state(false);
  let keyError = $state<string | null>(null);
  let keySkipped = $state(false);
  const step2Done = $derived(!!snap.keys.admin_key_tail || keySkipped);
  async function saveKey() {
    keyBusy = true;
    keyError = null;
    try {
      app.apply(await api.saveAdminKey("claude", key));
      key = "";
    } catch (e) {
      keyError = errorText(e);
    } finally {
      keyBusy = false;
    }
  }

  // Step 3: sync.
  let syncOpen = $state(false);
  let address = $state("");
  let syncBusy = $state(false);
  let syncError = $state<string | null>(null);
  const step3Done = $derived(snap.sync.configured);
  $effect(() => {
    if (app.wantSync) {
      syncOpen = true;
      app.wantSync = false;
    }
  });
  async function saveAddress() {
    syncBusy = true;
    syncError = null;
    try {
      app.apply(await api.setSyncAddress(address));
      address = "";
    } catch (e) {
      syncError = errorText(e);
    } finally {
      syncBusy = false;
    }
  }

  const current = $derived(!step1Done ? 1 : !step2Done ? 2 : !step3Done ? 3 : 0);

  // Reading progress, and a rough time left.
  const done = $derived(scan.progress.files_done);
  const total = $derived(scan.progress.files_total);
  let started: { at: number; done: number } | null = null;
  const left = $derived.by(() => {
    if (!scan.running || !total) return "";
    if (!started || done < started.done) started = { at: Date.now(), done };
    const rate = (done - started.done) / Math.max(1, Date.now() - started.at);
    if (rate <= 0) return "Working out how long this takes.";
    const ms = (total - done) / rate;
    const min = Math.round(ms / 60000);
    return min < 1 ? "Less than a minute left." : min === 1 ? "About 1 minute left." : `About ${min} minutes left.`;
  });

  // Found so far: every row from this computer since its first log.
  let all = $state.raw<UsageRow[]>([]);
  $effect(() => {
    const from = snap.local_earliest_hour;
    void app.rows; // reload as more is read
    if (from === null) {
      all = [];
      return;
    }
    api.usage(from, Math.floor(Date.now() / 1000) + 3600).then((r) => (all = r.filter((x) => x.machine === snap.settings.machine_id)));
  });
  const foundTotals = $derived(totals(all, app.prices));
  const closest = $derived.by(() => {
    const readings = snap.limits.claude?.readings ?? [];
    const sorted = readings.map((l) => ({ l, left: pace(l, app.now).leftPct })).sort((a, b) => a.left - b.left);
    return sorted[0] ?? null;
  });

  async function finish() {
    try {
      app.apply(await api.updateSettings({ first_run_done: true }));
      app.go("home");
    } catch (e) {
      app.say(errorText(e), true);
    }
  }
</script>

<div class="grid gap-5 wide:grid-cols-[minmax(0,806fr)_minmax(0,470fr)]">
  <section class="card min-w-0 !px-8 !pt-7">
    <h2 class="text-title font-bold tracking-tight">Set up Token Tracker</h2>
    <p class="mt-2 text-body muted">Three steps. The first one is enough to see your tokens; the other two add cost and your second computer.</p>

    <ol class="mt-6 flex flex-col gap-[14px]">
      <!-- 1. Connect Claude -->
      <li class="step" class:done={step1Done} class:now={current === 1}>
        <span class="num" aria-hidden="true">{#if step1Done}<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5" /></svg>{:else}1{/if}</span>
        <div class="min-w-0 flex-1">
          <h3 class="text-label font-semibold">Connect Claude</h3>
          <p class="mt-1 text-small muted">
            {#if found}
              Found Claude Code session logs on this computer, from {fromDate} to today.
            {:else if scan.first_done}
              No Claude Code session logs on this computer yet. That's fine: add the admin key or sync to see usage from elsewhere.
            {:else if logs?.state === "error"}
              {logs.message}
            {:else}
              Looking for Claude Code session logs on this computer.
            {/if}
          </p>
        </div>
        {#if step1Done}<span class="text-small font-semibold text-accent">Done</span>{:else}<span class="text-small muted">Looking</span>{/if}
      </li>

      <!-- 2. Admin key -->
      <li class="step" class:done={step2Done} class:now={current === 2} class:later={current !== 2 && !step2Done}>
        <span class="num" aria-hidden="true">{#if step2Done}<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5" /></svg>{:else}2{/if}</span>
        <div class="min-w-0 flex-1">
          <h3 class="text-label font-semibold">Add your Console admin key (optional)</h3>
          {#if snap.keys.admin_key_tail}
            <p class="mt-1 text-small muted">Saved in .env on this computer, ends in {snap.keys.admin_key_tail}.</p>
          {:else if keySkipped}
            <p class="mt-1 text-small muted">Skipped. You can add it later in Settings.</p>
          {:else}
            <p class="mt-1 text-small muted">
              Adds cost from Anthropic's own usage report. Without it, cost is worked out from the price table. Make one in Claude Console, under Settings, then
              Admin keys. It is saved in .env on this computer only.
            </p>
            {#if current === 2}
              <label class="label mt-4" for="first-key">Admin key</label>
              <form class="flex flex-wrap items-center gap-3" onsubmit={(e) => (e.preventDefault(), saveKey())}>
                <input id="first-key" class="field min-w-[220px] flex-1" type="password" placeholder="Paste your admin key" bind:value={key} autocomplete="off" />
                <button class="btn btn-primary" type="submit" disabled={keyBusy || !key.trim()}>{keyBusy ? "Checking" : "Save key"}</button>
                <button class="link" type="button" onclick={() => (keySkipped = true)}>Skip for now</button>
              </form>
              {#if keyError}<p class="mt-2 text-small font-medium text-error" role="alert">{keyError}</p>{/if}
            {/if}
          {/if}
        </div>
        {#if step2Done}<span class="text-small font-semibold text-accent">{keySkipped && !snap.keys.admin_key_tail ? "Skipped" : "Done"}</span>{/if}
      </li>

      <!-- 3. Sync -->
      <li class="step" class:done={step3Done} class:now={syncOpen && !step3Done} class:later={!syncOpen && !step3Done}>
        <span class="num" aria-hidden="true">{#if step3Done}<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5" /></svg>{:else}3{/if}</span>
        <div class="min-w-0 flex-1">
          <h3 class="text-label font-semibold">Sync with your other computer (optional)</h3>
          {#if step3Done}
            <p class="mt-1 text-small muted">Sync is on, through {snap.keys.sync_host}.</p>
          {:else}
            <p class="mt-1 text-small muted">Enter the same sync address on your PC and your MacBook, so each one shows the full picture.</p>
            {#if syncOpen}
              <label class="label mt-4" for="first-sync">Sync address</label>
              <form class="flex flex-wrap items-center gap-3" onsubmit={(e) => (e.preventDefault(), saveAddress())}>
                <input
                  id="first-sync"
                  class="field min-w-[220px] flex-1"
                  placeholder="https://token-tracker-sync.your-name.workers.dev/your-private-key"
                  bind:value={address}
                  autocomplete="off"
                  spellcheck="false"
                />
                <button class="btn btn-primary" type="submit" disabled={syncBusy || !address.trim()}>{syncBusy ? "Checking" : "Turn on sync"}</button>
                <button class="link" type="button" onclick={() => (syncOpen = false)}>Not now</button>
              </form>
              {#if syncError}<p class="mt-2 text-small font-medium text-error" role="alert">{syncError}</p>{/if}
            {/if}
          {/if}
        </div>
        {#if step3Done}
          <span class="text-small font-semibold text-accent">Done</span>
        {:else if !syncOpen}
          <button class="btn shrink-0" disabled={!step1Done} onclick={() => (syncOpen = true)}>Set up sync</button>
        {/if}
      </li>
    </ol>

    <div class="mt-7 flex flex-wrap items-center gap-5">
      <button class="btn btn-primary" disabled={!step1Done} onclick={finish}>Show my usage</button>
      <p class="text-small muted">{step1Done ? "The optional steps can be finished later in Settings." : "This is ready once the first step is done."}</p>
    </div>
  </section>

  <div class="flex min-w-0 flex-col gap-5">
    <section class="dark-card" aria-live="polite">
      <h2 class="text-label font-semibold text-on-dark-muted">Reading your Claude Code history</h2>
      {#if total}
        <p class="mt-3 flex flex-wrap items-baseline gap-x-3">
          <span class="text-figure font-bold tracking-tight tabular">{scan.running ? `${done} of ${total}` : `All ${total}`}</span>
          <span class="text-body text-on-dark-muted">session logs</span>
        </p>
        <div class="mt-4"><Meter value={(done / total) * 100} dark label="Session logs read" /></div>
        <p class="mt-4 text-small font-medium">
          {#if scan.running}{left} You can keep going with setup while this runs.{:else}Done. New sessions are read as they happen.{/if}
        </p>
      {:else if scan.first_done}
        <p class="mt-3 text-figure font-bold tracking-tight">None yet</p>
        <p class="mt-2 text-small font-medium">New sessions are read as they happen.</p>
      {:else}
        <p class="mt-3 text-figure font-bold tracking-tight">Looking</p>
        <p class="mt-2 text-small font-medium">Finding the log folder on this computer.</p>
      {/if}
    </section>

    <section class="card">
      <h2 class="text-heading font-bold">Found so far</h2>
      <p class="mt-1 text-small muted">These numbers grow as the reading carries on.</p>
      <div class="mt-4 flex flex-col gap-3">
        <div class="rounded-tile bg-tile px-5 py-4">
          <p class="text-small muted">Tokens{fromDate ? ` since ${fromDate}` : ""}</p>
          <p class="mt-1 text-[30px] leading-[1.1] font-bold tabular">{tokens(snap.local_tokens)}</p>
        </div>
        <div class="rounded-tile bg-tile px-5 py-4">
          <p class="text-small muted">At API prices, from the price table</p>
          <p class="mt-1 text-[30px] leading-[1.1] font-bold tabular">{money(foundTotals.cost)}</p>
        </div>
        <div class="rounded-tile bg-tile px-5 py-4">
          <p class="text-small muted">Limits</p>
          {#if closest}
            <p class="mt-1 font-semibold">{closest.l.name}: {pct(closest.left)} left</p>
          {:else}
            <p class="mt-1 font-semibold">Shown once Claude is checked, in a few seconds</p>
          {/if}
        </div>
      </div>
    </section>
  </div>
</div>

<style>
  .step {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 20px 24px;
    border-radius: var(--radius-week);
    border: 3px solid transparent;
    background: var(--color-surface);
  }
  .step.done {
    background: var(--color-tile);
  }
  .step.now {
    border-color: var(--color-ink);
    align-items: flex-start;
  }
  .step.later {
    border: 2px dashed var(--color-track);
    padding: 21px 25px;
  }
  .num {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 40px;
    height: 40px;
    border-radius: 999px;
    font-weight: 700;
    border: 2px solid var(--color-ink);
  }
  .step.done .num {
    background: var(--color-accent);
    border-color: var(--color-accent);
    color: var(--color-on-dark);
  }
  .step.now .num {
    background: var(--color-ink);
    color: var(--color-on-dark);
  }
</style>
