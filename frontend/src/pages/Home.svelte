<script lang="ts">
  import Ledger from "../components/Ledger.svelte";
  import Warnings from "../components/Warnings.svelte";
  import { data, loadNetWorth, otherHalf, ui } from "../lib/data.svelte";
  import { money } from "../lib/format";
  import { isIncomingHalf } from "../lib/kinds";

  // a pair is shown once, from the side the money left
  const transactions = $derived(
    data.transactions.filter((t) => !(isIncomingHalf(t.kind) && otherHalf(t))),
  );
</script>

{#if data.accounts.length}
  <div class="head">
    <div>
      <h2>Net worth</h2>
      {#if data.netWorth.status === "ready"}
        <p class="figure">{money(data.netWorth.total)}</p>
      {:else if data.netWorth.status === "loading"}
        <p class="figure muted">Getting prices…</p>
      {:else}
        <p class="error">{data.netWorth.message}</p>
        <button type="button" onclick={loadNetWorth}>Try again</button>
      {/if}
    </div>
  </div>
  <Warnings warnings={data.warnings} showAccount />
  <Ledger {transactions} />
{:else}
  <div class="empty">
    <h1>Add your first account</h1>
    <p>
      Start with the one you use most. You can enter what's already in it next, as an opening balance.
    </p>
    <button class="primary" type="button" onclick={() => (ui.dialog = { type: "account" })}>
      Add account
    </button>
  </div>
{/if}
