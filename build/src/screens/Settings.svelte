<script lang="ts">
  // Settings: sync between computers, the plan price, the admin key, app
  // options and this computer's data. Changes save as they are made.
  import { app } from "../lib/app.svelte.ts";
  import { api, copyText, errorText, pickSavePath } from "../lib/api.ts";
  import { applyFilter, inSpan, totals } from "../lib/data.ts";
  import { rangeFor } from "../lib/dates.ts";
  import { ago, tokens } from "../lib/format.ts";
  import Switch from "../components/Switch.svelte";
  import Message from "../components/Message.svelte";

  const snap = $derived(app.snap!);
  const s = $derived(snap.settings);
  const sync = $derived(snap.sync);
  const week = $derived(rangeFor("week", app.today, app.weekStart));
  const trayWord = $derived(snap.os === "macOS" ? "menu bar" : "tray");

  function weekTokens(id: string) {
    return totals(inSpan(applyFilter(app.rows, { provider: "all", computer: id }, app.enabled), week.start, week.end), app.prices).tokens;
  }

  async function save(patch: Parameters<typeof api.updateSettings>[0]) {
    try {
      app.apply(await api.updateSettings(patch));
    } catch (e) {
      app.say(errorText(e), true);
    }
  }

  // ----- sync -----
  let editingAddress = $state(false);
  let address = $state("");
  let addressBusy = $state(false);
  let addressError = $state<string | null>(null);

  async function saveAddress() {
    addressBusy = true;
    addressError = null;
    try {
      app.apply(await api.setSyncAddress(address));
      editingAddress = false;
      address = "";
      app.say("Sync is on. Use the same address on your other computer.");
    } catch (e) {
      addressError = errorText(e);
    } finally {
      addressBusy = false;
    }
  }

  async function copyAddress() {
    const full = await api.syncAddress();
    if (full && (await copyText(full))) app.say("Sync address copied. Paste it into Settings on your other computer.");
    else app.say("Couldn't copy the sync address.", true);
  }

  function turnOffSync() {
    app.modal = {
      kind: "confirm",
      title: "Turn off sync?",
      body: "This computer stops sending and getting usage. What it already has stays, and the sync copy keeps everything.",
      action: "Turn off sync",
      danger: true,
      run: async () => {
        app.apply(await api.removeSyncAddress());
        editingAddress = false;
        app.say("Sync is off.");
      },
    };
  }

  async function syncNow() {
    await api.runJob("sync");
    app.soon(400);
  }

  // ----- computer names -----
  let renaming = $state<string | null>(null);
  let newName = $state("");
  async function rename() {
    if (!renaming) return;
    try {
      app.apply(await api.renameMachine(renaming, newName));
      renaming = null;
    } catch (e) {
      app.say(errorText(e), true);
    }
  }

  // ----- plan -----
  const plans = [
    { name: "Pro", price: 20 },
    { name: "Max 5x", price: 100 },
    { name: "Max 20x", price: 200 },
    { name: "Other", price: 0 },
  ];
  const planChoice = $derived(plans.some((p) => p.name === s.plan_name) ? s.plan_name : "Other");
  let priceText = $state("");
  $effect(() => {
    priceText = String(s.plan_price_month);
  });
  function pickPlan(name: string) {
    const p = plans.find((x) => x.name === name)!;
    save(p.price ? { plan_name: name, plan_price_month: p.price } : { plan_name: name });
  }
  function savePrice() {
    const v = Number(priceText.replace(/[$,\s]/g, ""));
    if (!Number.isFinite(v) || v < 0) {
      app.say("The plan price is a number of dollars a month, like 200.", true);
      priceText = String(s.plan_price_month);
      return;
    }
    if (v !== s.plan_price_month) save({ plan_price_month: v });
  }

  // ----- admin key -----
  const account = $derived(snap.sources["claude:account"]);
  const refused = $derived(account?.state === "error" && account.error_kind === "KeyRefused");
  let editingKey = $state(false);
  let key = $state("");
  let keyBusy = $state(false);
  let keyError = $state<string | null>(null);
  async function saveKey() {
    keyBusy = true;
    keyError = null;
    try {
      app.apply(await api.saveAdminKey("claude", key));
      editingKey = false;
      key = "";
      app.say("Admin key saved. API use shows up in a minute.");
    } catch (e) {
      keyError = errorText(e);
    } finally {
      keyBusy = false;
    }
  }
  function removeKey() {
    app.modal = {
      kind: "confirm",
      title: "Remove the admin key?",
      body: "API use from the Console report stops updating. Usage already read stays.",
      action: "Remove key",
      danger: true,
      run: async () => {
        app.apply(await api.removeAdminKey("claude"));
        editingKey = false;
      },
    };
  }

  // ----- your data -----
  async function exportCsv() {
    const path = await pickSavePath("token-tracker-usage.csv");
    if (!path) return;
    try {
      const n = await api.exportCsv(path);
      app.say(`Saved ${n.toLocaleString()} rows to the CSV file.`);
    } catch (e) {
      app.say(errorText(e), true);
    }
  }
  function clearThis() {
    app.modal = {
      kind: "confirm",
      title: "Clear this computer?",
      body: "This deletes this computer's copy of your usage and reads the logs again from scratch. The other computer and the sync copy keep theirs. This can't be undone.",
      action: "Clear this computer",
      danger: true,
      run: async () => {
        app.apply(await api.clearThisComputer());
        app.go("home");
      },
    };
  }

  const releases = "https://github.com/shayden649/token-tracker/releases";
</script>

<div class="grid items-start gap-5 wide:grid-cols-[minmax(0,836fr)_minmax(0,440fr)]">
  <section class="card min-w-0">
    <h2 class="text-title font-bold tracking-tight">Settings</h2>
    <p class="mt-[6px] text-body muted">Sync, your plan and your keys. Everything here stays on your computers.</p>

    <!-- Sync -->
    <section class="mt-5 rounded-week bg-tile p-[22px]">
      <div class="flex items-start justify-between gap-4">
        <div class="min-w-0">
          <h3 class="text-heading font-bold">Sync between computers</h3>
          <p class="mt-1 text-small muted">
            Through your own Cloudflare Worker, on the free plan.
            {#if sync.configured}{sync.running ? "Syncing now." : `Synced ${ago(sync.last_ok, app.now)}.`}{:else}Off for now.{/if}
          </p>
        </div>
        {#if sync.configured}
          <button class="btn shrink-0" disabled={sync.running} onclick={syncNow}>{app.syncFailing ? "Try again" : "Sync now"}</button>
        {/if}
      </div>

      {#if app.syncFailing}
        <div class="mt-4">
          <Message tone="error" title="Sync failed. Showing this computer only.">
            {sync.error} Check the address matches the one on your other computer, then press Try again.
          </Message>
        </div>
      {/if}

      <ul class="mt-4 flex flex-col gap-3">
        {#each snap.machines as m (m.id)}
          <li class="flex min-h-[68px] flex-wrap items-center gap-x-6 gap-y-2 rounded-tile bg-surface px-4 py-3">
            {#if renaming === m.id}
              <form class="flex flex-1 items-center gap-3" onsubmit={(e) => (e.preventDefault(), rename())}>
                <!-- svelte-ignore a11y_autofocus -->
                <input class="field !min-h-[44px] max-w-[320px]" bind:value={newName} aria-label="Name for {m.name}" autofocus maxlength="40" />
                <button class="btn btn-primary btn-sm !min-h-[44px]" type="submit">Save</button>
                <button class="btn btn-sm !min-h-[44px]" type="button" onclick={() => (renaming = null)}>Cancel</button>
              </form>
            {:else}
              <div class="min-w-0 flex-1">
                <p class="font-semibold">{m.name}</p>
                <p class="text-small muted">{m.is_self ? "This computer" : "Other computer"}</p>
              </div>
              <span class="text-small tabular">{tokens(weekTokens(m.id))} this week</span>
              <span class="w-[100px] text-small muted">Seen {m.is_self ? "now" : ago(m.last_seen, app.now)}</span>
              <button class="link" onclick={() => ((renaming = m.id), (newName = m.name))}>Rename</button>
            {/if}
          </li>
        {/each}
      </ul>

      <label class="label mt-4" for="sync-address">Sync address</label>
      {#if sync.configured && !editingAddress}
        <div class="flex min-h-[48px] items-center gap-3 rounded-field border-2 border-track bg-surface py-[5px] pr-[6px] pl-4">
          <span id="sync-address" class="min-w-0 flex-1 truncate">{snap.keys.sync_host}</span>
          <button class="btn btn-sm" onclick={copyAddress}>Copy</button>
          <button class="btn btn-sm" onclick={() => ((editingAddress = true), (address = ""), (addressError = null))}>Change</button>
        </div>
        <button class="link mt-3 text-small" onclick={turnOffSync}>Turn off sync</button>
      {:else}
        <form class="flex flex-wrap gap-3" onsubmit={(e) => (e.preventDefault(), saveAddress())}>
          <input
            id="sync-address"
            class="field min-w-[260px] flex-1 !bg-surface"
            placeholder="https://token-tracker-sync.your-name.workers.dev/your-private-key"
            bind:value={address}
            autocomplete="off"
            spellcheck="false"
          />
          <button class="btn btn-primary" type="submit" disabled={addressBusy || !address.trim()}>{addressBusy ? "Checking" : "Turn on sync"}</button>
          {#if editingAddress}<button class="btn" type="button" onclick={() => (editingAddress = false)}>Cancel</button>{/if}
        </form>
        {#if addressError}<p class="mt-2 text-small font-medium text-error" role="alert">{addressError}</p>{/if}
        <p class="mt-2 text-small muted">Use the same address on both computers. It ends in a private key, so keep it to yourself.</p>
      {/if}
    </section>

    <div class="mt-5 grid gap-5 md:grid-cols-2">
      <!-- Plan -->
      <section class="rounded-week bg-tile p-[22px]">
        <h3 class="text-heading font-bold">Your plan</h3>
        <p class="mt-1 text-small muted">Used to compare cost with what you pay.</p>
        <div class="mt-3 grid grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] gap-3">
          <div>
            <label class="label" for="plan">Claude plan</label>
            <select id="plan" class="field select !bg-surface" value={planChoice} onchange={(e) => pickPlan(e.currentTarget.value)}>
              {#each plans as p (p.name)}<option value={p.name}>{p.name}</option>{/each}
            </select>
          </div>
          <div>
            <label class="label" for="plan-price">A month</label>
            <div class="relative">
              <span class="pointer-events-none absolute top-1/2 left-4 -translate-y-1/2">$</span>
              <input
                id="plan-price"
                class="field !bg-surface !pl-8 tabular"
                inputmode="decimal"
                bind:value={priceText}
                onblur={savePrice}
                onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
              />
            </div>
          </div>
        </div>
      </section>

      <!-- Keys -->
      <section class="rounded-week bg-tile p-[22px]">
        <h3 class="text-heading font-bold">Keys</h3>
        <p class="mt-1 text-small muted">Kept in a private file, never synced.</p>
        <label class="label mt-3" for="admin-key">Anthropic admin key</label>
        {#if snap.keys.admin_key_tail && !editingKey}
          <div
            class="flex min-h-[48px] items-center gap-3 rounded-field border-2 bg-surface py-[5px] pr-[6px] pl-4"
            class:border-track={!refused}
            class:border-error={refused}
          >
            <span id="admin-key" class="min-w-0 flex-1 truncate" class:muted={!refused}>Ends in {snap.keys.admin_key_tail}</span>
            <button class="btn btn-sm" onclick={() => ((editingKey = true), (key = ""), (keyError = null))}>Replace</button>
          </div>
          {#if !refused}<button class="link mt-2 text-small" onclick={removeKey}>Remove key</button>{/if}
        {:else}
          <form class="flex gap-2" onsubmit={(e) => (e.preventDefault(), saveKey())}>
            <input
              id="admin-key"
              class="field min-w-0 flex-1 !bg-surface"
              type="password"
              placeholder="Paste your admin key"
              bind:value={key}
              autocomplete="off"
              spellcheck="false"
            />
            <button class="btn btn-primary btn-sm !min-h-[48px]" type="submit" disabled={keyBusy || !key.trim()}>{keyBusy ? "Checking" : "Save"}</button>
            {#if editingKey}<button class="btn btn-sm !min-h-[48px]" type="button" onclick={() => (editingKey = false)}>Cancel</button>{/if}
          </form>
          {#if keyError}<p class="mt-2 text-small font-medium text-error" role="alert">{keyError}</p>{/if}
          {#if !snap.keys.admin_key_tail}<p class="mt-2 text-small muted">Optional. Adds API use from Claude Console's usage report.</p>{/if}
        {/if}
      </section>
    </div>

    {#if refused && !editingKey}
      <div class="mt-4">
        <Message tone="error" title="Anthropic refused the admin key">
          It may have been deleted or rotated. Make a new admin key in Claude Console, under Settings, then Admin keys, and replace it here. Until then API use isn't
          updated.
          {#snippet actions()}
            <button class="btn btn-danger-fill btn-sm !min-h-[44px]" onclick={() => ((editingKey = true), (key = ""), (keyError = null))}>Replace key</button>
          {/snippet}
        </Message>
      </div>
    {/if}

    <div class="mt-5 flex flex-wrap items-baseline justify-between gap-3 px-1">
      <p class="text-small muted">Token Tracker {snap.version.replace(/\.0$/, "")} on {snap.os}. Both computers need the same version to sync.</p>
      <button class="link" onclick={() => api.openUrl(releases)}>Check for updates</button>
    </div>
  </section>

  <section class="card min-w-0">
    <h2 class="text-heading font-bold">App</h2>
    <div class="mt-4 flex flex-col gap-[18px]">
      <Switch
        checked={s.start_with_computer}
        label="Start with the computer"
        caption="Opens quietly in the {trayWord}"
        onchange={(v) => save({ start_with_computer: v })}
      />
      <Switch checked={s.keep_running_when_closed} label="Keep running when closed" caption="So limits stay up to date" onchange={(v) => save({ keep_running_when_closed: v })} />
      <Switch checked={s.tray_meter} label="Show limits in the {trayWord} icon" caption="The closest limit, as a small meter" onchange={(v) => save({ tray_meter: v })} />
      <div class="flex items-center justify-between gap-4">
        <label class="text-label font-semibold" for="week-start">Weeks start on</label>
        <select id="week-start" class="field select !w-[140px] !bg-surface" value={String(s.week_start)} onchange={(e) => save({ week_start: Number(e.currentTarget.value) })}>
          <option value="1">Monday</option>
          <option value="0">Sunday</option>
        </select>
      </div>
    </div>

    <div class="mt-5 border-t-2 border-tile pt-5">
      <h3 class="text-label font-bold">Your data</h3>
      <div class="mt-3 flex flex-wrap gap-3">
        <button class="btn" onclick={exportCsv}>Export as CSV</button>
        <button class="btn btn-danger" onclick={clearThis}>Clear this computer</button>
      </div>
      <p class="mt-4 text-small muted">Clearing removes this computer's copy only. The other computer and the sync copy keep theirs.</p>
    </div>
  </section>
</div>

<style>
  .select {
    appearance: none;
    padding-right: 40px;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='14' height='14' viewBox='0 0 24 24' fill='none' stroke='%232A1A47' stroke-width='2.6' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E");
    background-repeat: no-repeat;
    background-position: right 14px center;
  }
</style>
