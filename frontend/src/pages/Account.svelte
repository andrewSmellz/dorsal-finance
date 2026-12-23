<script lang="ts">
  import Ledger from "../components/Ledger.svelte";
  import Warnings from "../components/Warnings.svelte";
  import { accountById, data } from "../lib/data.svelte";
  import { money } from "../lib/format";
  import { ACCOUNT_KINDS } from "../lib/kinds";

  let { id }: { id: string } = $props();

  const account = $derived(accountById(id));
  const kind = $derived(account ? ACCOUNT_KINDS[account.kind] : "");
</script>

{#if account}
  <div class="head">
    <div>
      <h1>{account.name}</h1>
      {#if kind.toLowerCase() !== account.name.toLowerCase()}<p class="muted">{kind}</p>{/if}
    </div>
    <div>
      {#if account.holdings.length}<h2>Cash</h2>{/if}
      <div class="figures">
        {#each account.balances as balance (balance.currency)}
          <p class="figure">{money(balance)}</p>
        {/each}
      </div>
    </div>
  </div>

  <Warnings warnings={data.warnings.filter((w) => w.account_id === id)} />

  {#if account.holdings.length}
    <section class="section">
      <h2>Holdings</h2>
      <div class="scroll">
        <table>
          <thead>
            <tr><th>Ticker</th><th>Quantity</th><th>What you paid</th></tr>
          </thead>
          <tbody>
            {#each account.holdings as holding (holding.ticker)}
              <tr>
                <td>{holding.ticker}</td>
                <td>{holding.quantity}</td>
                <td>{money(holding.cost_basis)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  {/if}

  <Ledger transactions={data.transactions.filter((t) => t.account_id === id)} oneAccount />
{:else}
  <div class="empty">
    <h1>That account doesn't exist</h1>
    <p><a href="#/">Back to transactions</a></p>
  </div>
{/if}
