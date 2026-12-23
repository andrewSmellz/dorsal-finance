<script lang="ts">
  import { data, ui, type LoadedAccount } from "../lib/data.svelte";
  import { money } from "../lib/format";
  import { ACCOUNT_GROUPS } from "../lib/kinds";
  import { route } from "../lib/route.svelte";

  const groups = $derived(
    ACCOUNT_GROUPS.map(({ title, kinds }) => ({
      title,
      accounts: data.accounts.filter((a) => kinds.includes(a.kind)),
    })).filter((g) => g.accounts.length > 0),
  );
  const current = $derived(route.current.page === "account" ? route.current.id : null);

  function tickers({ holdings }: LoadedAccount): string {
    const names = holdings.slice(0, 2).map((h) => h.ticker);
    return names.join(", ") + (holdings.length > 2 ? "…" : "");
  }
</script>

{#each groups as group (group.title)}
  <h2>{group.title}</h2>
  <ul>
    {#each group.accounts as account (account.id)}
      <li>
        <a href="#/accounts/{account.id}" aria-current={account.id === current ? "page" : undefined}>
          <span class="name">{account.name}</span>
          <span class="held">
            {#each account.balances as balance (balance.currency)}
              <div>{money(balance)}</div>
            {/each}
            {#if account.holdings.length}
              <div class="small muted">cash, plus {tickers(account)}</div>
            {/if}
          </span>
        </a>
      </li>
    {/each}
  </ul>
{/each}
<button type="button" onclick={() => (ui.dialog = { type: "account" })}>Add account</button>
