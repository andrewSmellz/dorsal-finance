<script lang="ts">
  import { ui } from "../lib/data.svelte";
  import { showDate } from "../lib/format";
  import type { Transaction } from "../lib/types";
  import Entry from "./Entry.svelte";

  /** `oneAccount` is set on an account's own page, where its name isn't repeated. */
  let { transactions, oneAccount = false }: { transactions: Transaction[]; oneAccount?: boolean } =
    $props();

  let shown = $state(100);
  // the API sends newest first, so each day's entries are already together
  const days = $derived(
    [...Map.groupBy(transactions.slice(0, shown), (t) => t.occurred_on)].map(([date, entries]) => ({
      date,
      entries,
    })),
  );
</script>

{#if transactions.length}
  <section class="section" aria-label="Transactions">
    {#each days as { date, entries } (date)}
      <div class="day">
        <h3>{showDate(date)}</h3>
        <ul>
          {#each entries as transaction (transaction.id)}
            <li><Entry {transaction} {oneAccount} /></li>
          {/each}
        </ul>
      </div>
    {/each}
    {#if transactions.length > shown}
      <button class="more" type="button" onclick={() => (shown += 100)}>Show older transactions</button>
    {/if}
  </section>
{:else}
  <div class="empty">
    <h2>No transactions yet</h2>
    <p>Enter an opening balance to record what's already there, or add your latest purchase.</p>
    <button type="button" onclick={() => (ui.dialog = { type: "transaction", kind: "opening_balance" })}>
      Enter opening balance
    </button>
  </div>
{/if}
