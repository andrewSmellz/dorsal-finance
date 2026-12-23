<script lang="ts">
  import type { Snippet } from "svelte";
  import { refresh, toast, ui } from "../lib/data.svelte";

  interface Props {
    title: string;
    submit: string;
    /** Does the work and returns the message to show, or throws what went wrong. */
    save: () => Promise<string>;
    /** Same, but returns null if the user changed their mind. */
    remove?: () => Promise<string | null>;
    /** Runs once the new data has loaded. */
    after?: () => void;
    children: Snippet;
  }
  let { title, submit, save, remove, after, children }: Props = $props();

  let busy = $state(false);
  let error = $state("");

  async function run(action: () => Promise<string | null>) {
    if (busy) return;
    busy = true;
    error = "";
    try {
      const message = await action();
      if (message) {
        await refresh();
        after?.();
        ui.dialog = null;
        toast(message);
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<dialog
  aria-labelledby="dialog-title"
  onclose={() => (ui.dialog = null)}
  {@attach (el) => (el as HTMLDialogElement).showModal()}
>
  <form
    novalidate
    onsubmit={(e) => {
      e.preventDefault();
      void run(save);
    }}
  >
    <h2 id="dialog-title">{title}</h2>
    <div class="fields">{@render children()}</div>
    <div role="alert">
      {#if error}<p class="error">{error}</p>{/if}
    </div>
    <div class="actions">
      {#if remove}
        <button class="danger" type="button" disabled={busy} onclick={() => run(remove)}>Delete</button>
      {/if}
      <button type="button" disabled={busy} onclick={() => (ui.dialog = null)}>Cancel</button>
      <button class="primary" disabled={busy}>{submit}</button>
    </div>
  </form>
</dialog>
