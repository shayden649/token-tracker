<script lang="ts">
  // Asks before something that can't easily be undone.
  import { app, type Modal } from "../lib/app.svelte.ts";
  import { errorText } from "../lib/api.ts";
  import Popup from "../components/Popup.svelte";

  let { modal }: { modal: Extract<Modal, { kind: "confirm" }> } = $props();
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function run() {
    busy = true;
    error = null;
    try {
      await modal.run();
      if (app.modal === modal) app.modal = null;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Popup label={modal.title} width={520} onclose={() => (app.modal = null)}>
  <div class="px-7 pt-7 pb-6">
    <h2 class="text-heading font-bold">{modal.title}</h2>
    <p class="mt-2 muted">{modal.body}</p>
    {#if error}<p class="mt-3 text-small font-medium text-error" role="alert">{error}</p>{/if}
    <div class="mt-6 flex justify-end gap-3">
      <button class="btn" data-autofocus onclick={() => (app.modal = null)}>Cancel</button>
      <button class={["btn", modal.danger ? "btn-danger-fill" : "btn-primary"]} disabled={busy} onclick={run}>{modal.action}</button>
    </div>
  </div>
</Popup>
