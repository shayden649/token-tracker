<script lang="ts">
  // Add provider: four numbered steps. Choose a provider, where its usage comes
  // from, where its limits come from (optional), and its prices (optional).
  // Only step 2 is needed to turn a provider on.
  import { untrack } from "svelte";
  import { app } from "../lib/app.svelte.ts";
  import { api, errorText } from "../lib/api.ts";
  import type { ProviderInfo } from "../lib/types.ts";
  import Popup from "../components/Popup.svelte";
  import Message from "../components/Message.svelte";
  import Status from "../components/Status.svelte";

  let { id }: { id: string | null } = $props();

  type Option = ProviderInfo & { enabled: boolean };
  const options: Option[] = [
    ...(app.snap?.providers ?? []).map((p) => ({ ...p })),
    ...(app.snap?.planned ?? []).map((p) => ({ ...p, enabled: false })),
  ];

  const start = untrack(() => id);
  let chosen = $state<string | null>(start);
  let step = $state(start ? 2 : 1);
  const p = $derived(options.find((o) => o.id === chosen) ?? null);
  const company = $derived(p?.id === "claude" ? "Anthropic" : p?.id === "chatgpt" ? "OpenAI" : p?.id === "gemini" ? "Google" : p?.id === "grok" ? "xAI" : (p?.name ?? ""));
  const usage = $derived(p?.sources.filter((s) => s.kind.startsWith("Usage")) ?? []);
  const limits = $derived(p?.sources.find((s) => s.kind === "Limits") ?? null);
  const plan = $derived(p?.plan_family.replace(new RegExp(`^${p.name.split(" ")[0]} `), "") ?? "");

  let key = $state("");
  let keyBusy = $state(false);
  let keyError = $state<string | null>(null);
  const keySaved = $derived(p?.id === "claude" && !!app.snap?.keys.admin_key_tail);

  function choose(o: Option) {
    chosen = o.id;
    step = 2;
  }

  async function checkKey() {
    if (!p) return;
    keyBusy = true;
    keyError = null;
    try {
      app.apply(await api.saveAdminKey(p.id, key));
      key = "";
      app.say("Key saved.");
    } catch (e) {
      keyError = errorText(e);
    } finally {
      keyBusy = false;
    }
  }

  async function turnOn() {
    if (!p) return;
    try {
      app.apply(await api.setProviderEnabled(p.id, true));
      app.modal = null;
      app.say(`${p.name} is on. Its usage shows up as it's read.`);
    } catch (e) {
      app.say(errorText(e), true);
    }
  }

  const nextLabel = $derived(step === 2 ? "Next: limits" : step === 3 ? "Next: prices" : p?.built ? `Turn on ${p.name}` : "Not built yet");
  function next() {
    if (step < 4) step += 1;
    else if (p?.built) turnOn();
  }

  const tick = `<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>`;
</script>

<Popup label={p ? `Add ${p.name}` : "Add a provider"} width={760} onclose={() => (app.modal = null)}>
  <div class="flex max-h-[calc(100vh-64px)] flex-col px-7 pt-7 pb-6">
    <div class="flex items-baseline justify-between gap-4">
      <h2 class="text-heading font-bold">{p ? `Add ${p.name}` : "Add a provider"}</h2>
      <p class="text-small muted">Step {step} of 4</p>
    </div>
    <p class="mt-1 max-w-[620px] text-small muted">
      Every provider plugs in the same way: where its usage comes from, where its limits come from, and its prices. You can finish the last two later.
    </p>

    <ol class="mt-5 flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto">
      <!-- 1. Choose -->
      <li class="step" class:done={step > 1} class:now={step === 1}>
        <span class="num" aria-hidden="true">{#if step > 1}{@html tick}{:else}1{/if}</span>
        <div class="min-w-0 flex-1">
          <h3 class="text-label font-semibold">Choose a provider</h3>
          {#if step > 1 && p}
            <p class="mt-1 text-small muted">{p.name}, on your {plan} plan.</p>
          {:else}
            <ul class="mt-3 flex flex-col gap-2">
              {#each options as o (o.id)}
                <li>
                  <button
                    class="flex w-full items-center gap-3 rounded-tile bg-tile px-4 py-3 text-left hover:bg-track disabled:opacity-40"
                    disabled={o.enabled}
                    onclick={() => choose(o)}
                  >
                    <span class="grid h-[40px] w-[40px] place-items-center rounded-[12px] bg-surface font-bold text-ink-muted">{o.monogram}</span>
                    <span class="min-w-0 flex-1"><span class="block font-semibold">{o.name}</span><span class="block text-small muted">{o.summary}</span></span>
                    <span class="text-small muted">{o.enabled ? "Already on" : o.built ? "Ready" : "Not built yet"}</span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
        {#if step > 1}<button class="link text-small" onclick={() => (step = 1)}>Change</button>{/if}
      </li>

      {#if p}
        <!-- 2. Usage -->
        <li class="step" class:done={step > 2} class:now={step === 2} class:later={step < 2}>
          <span class="num" aria-hidden="true">{#if step > 2}{@html tick}{:else}2{/if}</span>
          <div class="min-w-0 flex-1">
            <h3 class="text-label font-semibold">Where usage comes from</h3>
            <p class="mt-1 text-small muted">
              {usage.length > 1 ? "Turn on at least one. Both together give the fullest picture." : "Where its token counts are read from."}
            </p>
            {#if step === 2}
              {#if !p.built}
                <div class="mt-3">
                  <Message title="{p.name} isn't built yet">
                    These are the places its numbers will come from. Once its module is added to Token Tracker, this is where you turn it on.
                  </Message>
                </div>
              {/if}
              <div class="mt-3 flex flex-col gap-3">
                {#each usage as s (s.id)}
                  <div class="rounded-tile bg-tile px-[18px] py-[14px]">
                    <div class="flex items-start justify-between gap-4">
                      <div class="min-w-0">
                        <p class="font-semibold">{s.name}</p>
                        <p class="mt-[2px] text-small muted">
                          {s.description}{#if s.needs_key}&nbsp;Saved in .env on this computer only.{/if}
                        </p>
                      </div>
                      {#if p.built && !s.needs_key}<Status status={app.snap?.sources[`${p.id}:${s.id}`]} />{/if}
                    </div>
                    {#if s.needs_key}
                      {#if keySaved}
                        <p class="mt-3 text-small font-semibold">Key saved, ends in {app.snap?.keys.admin_key_tail}.</p>
                      {:else}
                        <label class="label mt-3" for="key-{s.id}">Admin key</label>
                        <form class="flex flex-wrap gap-3" onsubmit={(e) => (e.preventDefault(), checkKey())}>
                          <input
                            id="key-{s.id}"
                            class="field min-w-[220px] flex-1 !bg-surface"
                            type="password"
                            placeholder="Paste your admin key"
                            bind:value={key}
                            disabled={!p.built}
                            autocomplete="off"
                          />
                          <button class="btn" type="submit" disabled={!p.built || keyBusy || !key.trim()}>{keyBusy ? "Checking" : "Check key"}</button>
                        </form>
                        {#if keyError}<p class="mt-2 text-small font-medium text-error" role="alert">{keyError}</p>{/if}
                      {/if}
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        </li>

        <!-- 3. Limits -->
        <li class="step" class:done={step > 3} class:now={step === 3} class:later={step < 3}>
          <span class="num" aria-hidden="true">{#if step > 3}{@html tick}{:else}3{/if}</span>
          <div class="min-w-0 flex-1">
            <h3 class="text-label font-semibold">Where limits come from (optional)</h3>
            <p class="mt-1 text-small muted">
              {#if limits}
                {p.name} has no official feed for plan limits, so it reads your account page{p.id === "claude" ? " through Claude Code's own sign-in" : ", like Claude"}.
              {:else}
                {p.name} has no plan limits to read, so this step is skipped.
              {/if}
            </p>
          </div>
        </li>

        <!-- 4. Prices -->
        <li class="step" class:now={step === 4} class:later={step < 4}>
          <span class="num" aria-hidden="true">4</span>
          <div class="min-w-0 flex-1">
            <h3 class="text-label font-semibold">Check the prices</h3>
            <p class="mt-1 text-small muted">Starts from {company}'s price page. You can edit the price table at any time.</p>
            {#if step === 4 && p.built}
              <button class="link mt-2 text-small" onclick={() => (app.modal = { kind: "prices", provider: p.id })}>Open the price table</button>
            {/if}
          </div>
        </li>
      {/if}
    </ol>

    <div class="mt-5 flex flex-wrap items-center justify-between gap-4 border-t-2 border-tile pt-5">
      <p class="text-small muted">{p ? "Steps 3 and 4 can be skipped and finished later." : "Planned providers can be looked at before they're built."}</p>
      <div class="flex gap-3">
        <button class="btn" onclick={() => (app.modal = null)}>Cancel</button>
        {#if p}
          <button class="btn btn-primary" data-autofocus disabled={step === 4 && !p.built} onclick={next}>{nextLabel}</button>
        {/if}
      </div>
    </div>
  </div>
</Popup>

<style>
  .step {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 18px 22px;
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
    padding: 19px 23px;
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
