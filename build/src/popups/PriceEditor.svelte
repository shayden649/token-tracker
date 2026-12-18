<script lang="ts">
  // The price table editor: one row per model, dollars per million tokens.
  // Models found in the logs without a price come first, in yellow.
  import { untrack } from "svelte";
  import { app } from "../lib/app.svelte.ts";
  import { api, errorText } from "../lib/api.ts";
  import { unpricedModels } from "../lib/data.ts";
  import { dayMonth, modelName, tokens } from "../lib/format.ts";
  import type { ModelPrice } from "../lib/types.ts";
  import Popup from "../components/Popup.svelte";
  import Message from "../components/Message.svelte";

  let { provider: providerProp }: { provider: string } = $props();
  // The popup edits one provider for as long as it is open.
  const provider = untrack(() => providerProp);

  interface Row {
    model: string;
    isNew: boolean;
    input: string;
    output: string;
    cache_write: string;
    cache_read: string;
  }

  const name = app.providerName(provider);
  const company = provider === "claude" ? "Anthropic" : name;
  const table = app.snap?.prices.find((t) => t.provider === provider);
  const fresh = unpricedModels(app.rows.filter((r) => r.provider === provider), app.prices);
  const str = (n: number | null | undefined) => (n === null || n === undefined ? "" : String(n));

  let rows = $state<Row[]>([
    ...fresh.map((m) => ({ model: m.model, isNew: true, input: "", output: "", cache_write: "", cache_read: "" })),
    ...(table?.models ?? []).map((m) => ({
      model: m.model,
      isNew: false,
      input: str(m.input),
      output: str(m.output),
      cache_write: str(m.cache_write),
      cache_read: str(m.cache_read),
    })),
  ]);
  let error = $state<string | null>(null);
  let busy = $state(false);

  const num = (s: string) => Number(s.replace(/[$,\s]/g, ""));
  const valid = (s: string) => s.trim() !== "" && Number.isFinite(num(s)) && num(s) >= 0;
  /** Cache write fills in at 1.25 times input until typed over. */
  function cacheHint(r: Row): string {
    if (!valid(r.input)) return "";
    const v = num(r.input) * 1.25;
    return String(Math.round(v * 1000) / 1000);
  }

  async function save() {
    error = null;
    const out: ModelPrice[] = [];
    for (const r of rows) {
      const filled = [r.input, r.output, r.cache_read, r.cache_write].filter((s) => s.trim() !== "").length;
      if (r.isNew && filled === 0) continue;
      if (![r.input, r.output, r.cache_read].every(valid) || (r.cache_write.trim() !== "" && !valid(r.cache_write))) {
        error = `${modelName(r.model)} needs a number for input, output and cache read${r.isNew ? ", or leave all four empty for now" : ""}.`;
        return;
      }
      out.push({
        model: r.model,
        input: num(r.input),
        output: num(r.output),
        cache_write: r.cache_write.trim() === "" ? null : num(r.cache_write),
        cache_read: num(r.cache_read),
      });
    }
    busy = true;
    try {
      app.apply(await api.savePrices(provider, out));
      app.modal = null;
      app.say("Prices saved. Every cost is updated.");
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function reset() {
    try {
      app.apply(await api.resetPrices(provider));
      app.modal = null;
      app.say(`Back to ${company}'s prices.`);
    } catch (e) {
      error = errorText(e);
    }
  }

  const kinds = [
    { key: "input", name: "Input" },
    { key: "output", name: "Output" },
    { key: "cache_write", name: "Cache write" },
    { key: "cache_read", name: "Cache read" },
  ] as const;
</script>

<Popup label="Edit {name}'s price table" width={832} onclose={() => (app.modal = null)}>
  <form class="flex max-h-[calc(100vh-64px)] flex-col px-7 pt-7 pb-6" onsubmit={(e) => (e.preventDefault(), save())}>
    <h2 class="text-heading font-bold">Edit {name}'s price table</h2>
    <p class="mt-1 text-small muted">
      Dollars per million tokens. {table?.edited ? "Edited by you." : `These started from ${company}'s price page, checked on ${table?.checked ?? "an unknown date"}.`} Every cost in
      the app updates when you save.
    </p>

    {#if fresh.length}
      <div class="mt-4">
        <Message title={fresh.length === 1 ? `${modelName(fresh[0].model)} has no price yet` : `${fresh.length} new models have no price yet`}>
          {#if fresh.length === 1}
            It showed up in your logs on {dayMonth(new Date(fresh[0].first * 1000))}. Its {tokens(fresh[0].tokens)} tokens are left out of every cost until you add its prices below.
          {:else}
            Their {tokens(fresh.reduce((a, m) => a + m.tokens, 0))} tokens are left out of every cost until you add their prices below.
          {/if}
        </Message>
      </div>
    {/if}

    <div class="mt-4 min-h-0 flex-1 overflow-y-auto pr-1">
      <div class="grid grid-cols-[minmax(150px,1fr)_repeat(4,118px)] gap-x-3 px-4 pb-2 text-small muted" aria-hidden="true">
        <span>Model</span>
        {#each kinds as k (k.key)}<span>{k.name}</span>{/each}
      </div>
      <div class="flex flex-col gap-2">
        {#each rows as r, i (r.model)}
          <div class="grid grid-cols-[minmax(150px,1fr)_repeat(4,118px)] items-center gap-x-3 rounded-tile px-4 py-[10px]" class:bg-signal-soft={r.isNew} class:bg-tile={!r.isNew}>
            <div class="min-w-0">
              <p class="truncate font-semibold">{modelName(r.model)}</p>
              {#if r.isNew}<p class="text-small">New, needs prices</p>{/if}
            </div>
            {#each kinds as k (k.key)}
              <label class="money">
                <span aria-hidden="true">$</span>
                <input
                  class="min-w-0 flex-1 bg-transparent outline-none tabular"
                  inputmode="decimal"
                  aria-label="{modelName(r.model)} {k.name.toLowerCase()} price"
                  placeholder={k.key === "cache_write" ? cacheHint(r) : ""}
                  data-autofocus={r.isNew && i === 0 && k.key === "input" ? true : undefined}
                  bind:value={rows[i][k.key]}
                />
              </label>
            {/each}
          </div>
        {/each}
      </div>
    </div>

    <p class="mt-4 text-small muted">Cache write fills in at 1.25 times the input price, shown in grey. Type over it if your price is different.</p>
    {#if error}<p class="mt-2 text-small font-medium text-error" role="alert">{error}</p>{/if}

    <div class="mt-4 flex flex-wrap items-center justify-between gap-4 border-t-2 border-tile pt-5">
      <button class="link" type="button" disabled={!table?.edited} onclick={reset}>Reset to {company}'s prices</button>
      <div class="flex gap-3">
        <button class="btn" type="button" onclick={() => (app.modal = null)}>Cancel</button>
        <button class="btn btn-primary" type="submit" disabled={busy}>Save prices</button>
      </div>
    </div>
  </form>
</Popup>

<style>
  .money {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 48px;
    padding: 0 14px;
    border-radius: var(--radius-field);
    border: 2px solid var(--color-track);
    background: var(--color-surface);
  }
  .money:focus-within {
    border-color: var(--color-ink);
    box-shadow: 0 0 0 3px var(--color-signal);
  }
  .money input::placeholder {
    color: var(--color-ink-muted);
    opacity: 0.7;
  }
</style>
