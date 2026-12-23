<script lang="ts">
  import type { Money } from "../lib/types";

  interface Props {
    label: string;
    money: Money;
    hint?: string;
    fixedCurrency?: boolean;
  }
  let { label, money = $bindable(), hint, fixedCurrency = false }: Props = $props();
</script>

<div>
  <div class="pair">
    <label>{label} <input bind:value={money.value} inputmode="decimal" autocomplete="off" /></label>
    <label>
      Currency
      <input
        bind:value={money.currency}
        list="currencies"
        maxlength="3"
        autocomplete="off"
        disabled={fixedCurrency}
      />
    </label>
  </div>
  {#if hint}<p class="small muted">{hint}</p>{/if}
</div>
<datalist id="currencies">
  {#each ["CAD", "USD", "EUR", "GBP", "JPY", "AUD", "CHF", "MXN"] as code (code)}
    <option value={code}></option>
  {/each}
</datalist>
