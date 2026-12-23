<script lang="ts">
  import { accountName, categoryPath, otherHalf, ui } from "../lib/data.svelte";
  import { money, negate } from "../lib/format";
  import { FORMS, formKind, isIncomingHalf, isOutgoing } from "../lib/kinds";
  import type { Transaction } from "../lib/types";

  let { transaction: t, oneAccount }: { transaction: Transaction; oneAccount: boolean } = $props();

  const other = $derived(otherHalf(t));
  const kind = $derived(formKind(t.kind));

  const title = $derived.by(() => {
    const shares = t.position ? `${t.position.quantity} ${t.position.ticker}` : "";
    switch (kind) {
      case "expense":
        return categoryPath(t.category_id);
      case "refund":
        return `Refund for ${categoryPath(t.category_id)}`;
      case "buy":
        return `Bought ${shares}`;
      case "sell":
        return `Sold ${shares}`;
      case "opening_position":
        return `Already held ${shares}`;
      case "transfer":
        return "Transfer";
      default:
        return FORMS[kind].label;
    }
  });

  const where = $derived.by(() => {
    const own = accountName(t.account_id);
    if (!other || kind === "conversion") return oneAccount ? "" : own;
    const there = accountName(other.account_id);
    if (oneAccount) return `${isIncomingHalf(t.kind) ? "from" : "to"} ${there}`;
    return `${own} to ${there}`;
  });

  const isOpening = $derived(kind === "opening_balance" || kind === "opening_position");
  // with every account shown, a pair neither adds nor removes money
  const isNeutral = $derived(isOpening || (!oneAccount && other !== undefined));
  const isIncome = $derived(!isNeutral && !isOutgoing(t.kind));
  const amount = $derived.by(() => {
    if (!oneAccount && other && kind === "conversion") {
      return `${money(t.amount)} to ${money(other.amount)}`;
    }
    if (isNeutral) return money(t.amount);
    return isIncome ? `+${money(t.amount)}` : money(negate(t.amount));
  });
</script>

<button class="entry" type="button" onclick={() => (ui.dialog = { type: "transaction", edit: t })}>
  <span>
    {title}
    {#if t.note}<span class="note">{t.note}</span>{/if}
  </span>
  <span class="where muted">{where}</span>
  <span class={["amount", isIncome && "in"]}>{amount}</span>
</button>
