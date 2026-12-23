<script lang="ts">
  import { api } from "../lib/api";
  import { ui } from "../lib/data.svelte";
  import { ACCOUNT_KINDS, LIABILITIES } from "../lib/kinds";
  import type { NewAccount } from "../lib/types";
  import Dialog from "./Dialog.svelte";

  let account: NewAccount = $state({ name: "", kind: "chequing", allow_negative: false });

  async function save() {
    if (!account.name.trim()) throw new Error("Give the account a name.");
    const made = await api.addAccount(account);
    ui.lastAccount = made.id;
    return "Account added";
  }
</script>

<Dialog
  title="Add account"
  submit="Add account"
  {save}
  after={() => (location.hash = `#/accounts/${ui.lastAccount}`)}
>
  <label>Name <input bind:value={account.name} autocomplete="off" /></label>
  <label>
    Type
    <select
      bind:value={account.kind}
      onchange={() => (account.allow_negative = LIABILITIES.includes(account.kind))}
    >
      {#each Object.entries(ACCOUNT_KINDS) as [kind, label] (kind)}
        <option value={kind}>{label}</option>
      {/each}
    </select>
  </label>
  <label class="check">
    <input type="checkbox" bind:checked={account.allow_negative} />
    Can go below zero without a warning
  </label>
</Dialog>
