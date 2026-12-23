<script lang="ts">
  import { accountName } from "../lib/data.svelte";
  import { showDate } from "../lib/format";
  import type { Warning } from "../lib/types";

  let { warnings, showAccount = false }: { warnings: Warning[]; showAccount?: boolean } = $props();
</script>

{#if warnings.length}
  <section class="warnings" aria-label="Things to check">
    <h2>Something in your history doesn't add up</h2>
    <ul>
      {#each warnings as w}
        <li>
          {#if showAccount}<a href="#/accounts/{w.account_id}">{accountName(w.account_id)}</a>:{/if}
          {w.detail}, starting {showDate(w.occurred_on)}
        </li>
      {/each}
    </ul>
  </section>
{/if}
