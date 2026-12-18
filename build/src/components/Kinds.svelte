<script lang="ts">
  // "Kinds of tokens": cache read, input, cache write and output, largest first.
  import type { Kinds } from "../lib/data.ts";
  import { tokens } from "../lib/format.ts";
  import Meter from "./Meter.svelte";

  let { kinds }: { kinds: Kinds } = $props();

  const list = $derived(
    [
      { id: "cacheRead", name: "Read from cache", n: kinds.cacheRead },
      { id: "input", name: "Input", n: kinds.input },
      { id: "cacheWrite", name: "Written to cache", n: kinds.cacheWrite },
      { id: "output", name: "Output", n: kinds.output },
    ].sort((a, b) => b.n - a.n),
  );
  const top = $derived(Math.max(1, list[0].n));
  const caption = $derived.by(() => {
    const total = list.reduce((a, k) => a + k.n, 0);
    if (!total) return "No tokens on these dates.";
    switch (list[0].id) {
      case "cacheRead":
        return "Most tokens are re-read from cache, which is the cheapest kind.";
      case "output":
        return "Most tokens are output, which is the dearest kind.";
      case "input":
        return "Most tokens are fresh input, read for the first time.";
      default:
        return "Most tokens are written to cache, to be re-read cheaply later.";
    }
  });
</script>

<section class="card flex min-w-0 flex-1 flex-col">
  <h2 class="text-heading font-bold">Kinds of tokens</h2>
  <p class="mt-1 text-small muted">{caption}</p>
  <ul class="mt-4 flex flex-col gap-[14px]">
    {#each list as k (k.id)}
      <li>
        <div class="flex justify-between gap-3 tabular"><span class="font-semibold">{k.name}</span><span>{tokens(k.n)}</span></div>
        <div class="mt-[6px]"><Meter value={(k.n / top) * 100} height={10} label="{k.name}: {tokens(k.n)}" /></div>
      </li>
    {/each}
  </ul>
</section>
