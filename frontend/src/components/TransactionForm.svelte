<script lang="ts">
  import { api } from "../lib/api";
  import { accountById, accountName, categoryOptions, data, otherHalf, ui } from "../lib/data.svelte";
  import { parseNumber, today } from "../lib/format";
  import { FORMS, formKind, INVESTMENTS, isIncomingHalf, type FormKind } from "../lib/kinds";
  import { route } from "../lib/route.svelte";
  import type { Money, Transaction } from "../lib/types";
  import AmountField from "./AmountField.svelte";
  import Dialog from "./Dialog.svelte";

  interface Props {
    edit?: Transaction;
    /** what a new transaction starts as */
    kind?: FormKind;
  }
  let props: Props = $props();

  function start() {
    // a conversion is always edited from the side the money left
    const clicked = props.edit;
    const edit = clicked?.kind === "convert_in" ? (otherHalf(clicked) ?? clicked) : clicked;
    const other = edit && otherHalf(edit);
    const onPage = route.current.page === "account" ? accountById(route.current.id) : undefined;
    const account = edit?.account_id ?? (onPage ?? accountById(ui.lastAccount) ?? data.accounts[0]).id;
    return {
      edit,
      other,
      form: {
        kind: edit ? formKind(edit.kind) : (props.kind ?? "expense"),
        one: account,
        investment: account,
        from: account,
        to: "",
        category: edit?.category_id ?? "",
        amount: { value: "", currency: "CAD", ...edit?.amount },
        received: { value: "", currency: "USD", ...other?.amount },
        ticker: edit?.position?.ticker ?? "",
        quantity: edit?.position?.quantity ?? "",
        date: edit?.occurred_on ?? today(),
        note: edit?.note ?? "",
      },
    };
  }
  const { edit, other, form: initial } = start();
  let form = $state(initial);

  const spec = $derived(FORMS[form.kind]);
  const isConversion = $derived(form.kind === "conversion");

  type AccountKey = "one" | "investment" | "from" | "to";
  const accountFields = $derived<AccountKey[]>(spec.accounts === "two" ? ["from", "to"] : [spec.accounts]);
  const accountLabels = { one: "Account", investment: "Account", from: "From", to: "To" };

  function choices(key: AccountKey) {
    return data.accounts.filter((a) => {
      if (key === "investment") return INVESTMENTS.includes(a.kind);
      return !spec.cashSide || (a.kind === "cash") === (key === spec.cashSide);
    });
  }
  /** Picks a valid account wherever the current one doesn't suit this kind. */
  function fixAccounts() {
    for (const key of accountFields) {
      const list = choices(key);
      if (list.some((a) => a.id === form[key])) continue;
      form[key] = (list.find((a) => key !== "to" || a.id !== form.from) ?? list[0])?.id ?? "";
    }
  }
  if (!edit) fixAccounts();

  function missing(key: AccountKey): string {
    if (key === "investment") return "Add an investment account first.";
    return key === spec.cashSide ? "Add a physical cash account first." : "Add a bank account first.";
  }

  const categories = $derived(
    categoryOptions((c) => !c.archived || c.id === edit?.category_id || form.kind === "refund"),
  );

  const editing = $derived.by(() => {
    if (!edit) return "";
    if (!other || isConversion) return accountName(edit.account_id);
    const [from, to] = isIncomingHalf(edit.kind) ? [other, edit] : [edit, other];
    return `${accountName(from.account_id)} to ${accountName(to.account_id)}`;
  });

  const hint = $derived.by(() => {
    if (form.kind === "opening_balance") {
      return "What was in it on the date below. Use a minus sign for money you owe.";
    }
    return spec.shares ? "The whole amount, not the price per share." : undefined;
  });

  /** Turns what was typed into what the API takes, or throws what's wrong with it. */
  function read() {
    if (!form.date) throw new Error("Choose a date.");
    if (spec.category && !form.category) throw new Error("Choose a category.");
    if (spec.shares && !form.ticker.trim()) throw new Error("Enter a ticker, like XEQT.TO.");
    const money = (m: Money, label: string): Money => ({
      value: parseNumber(m.value, label),
      currency: m.currency.trim().toUpperCase() || "CAD",
    });
    return {
      position: spec.shares
        ? { ticker: form.ticker, quantity: parseNumber(form.quantity, "Quantity") }
        : null,
      amount: money(form.amount, "Amount"),
      received: isConversion ? money(form.received, "The amount you got") : null,
      category_id: spec.category ? form.category : null,
      common: { occurred_on: form.date, note: form.note.trim() || null },
    };
  }

  async function add() {
    const { position, amount, received, category_id, common } = read();
    const empty = accountFields.find((key) => !form[key]);
    if (empty) throw new Error(missing(empty));
    const account_id = form[accountFields[0]];

    switch (form.kind) {
      case "transfer":
      case "withdrawal":
      case "deposit":
        await api.addTransaction(form.kind, {
          from_account_id: form.from,
          to_account_id: form.to,
          amount,
          ...common,
        });
        break;
      case "conversion":
        await api.addTransaction("conversion", { account_id, from: amount, to: received, ...common });
        break;
      case "buy":
      case "sell":
        await api.addTransaction(form.kind, { account_id, position, total: amount, ...common });
        break;
      case "opening_balance":
        await api.addTransaction("opening", { account_id, opening: { cash: amount }, ...common });
        break;
      case "opening_position": {
        const opening = { shares: { position, cost_basis: amount } };
        await api.addTransaction("opening", { account_id, opening, ...common });
        break;
      }
      default:
        await api.addTransaction("cash-flow", {
          account_id,
          kind: form.kind,
          category_id,
          amount,
          ...common,
        });
    }
    ui.lastAccount = account_id;
    return `${spec.label} added`;
  }

  async function change(t: Transaction) {
    const { position, amount, received, category_id, common } = read();
    await api.editTransaction(t.id, { amount, position, category_id, ...common });
    // the two sides of a conversion have their own amounts
    if (received && other && received.value !== other.amount.value) {
      await api.editTransaction(other.id, {
        amount: received,
        position: null,
        category_id: null,
        ...common,
      });
    }
    return "Changes saved";
  }

  async function remove() {
    const both = other && !isConversion ? " It will be removed from both accounts." : "";
    if (!edit || !confirm(`Delete this ${spec.label.toLowerCase()}?${both}`)) return null;
    await api.deleteTransaction(edit.id);
    return `${spec.label} deleted`;
  }
</script>

<Dialog
  title={edit ? `Edit ${spec.label.toLowerCase()}` : "Add transaction"}
  submit={edit ? "Save changes" : "Add transaction"}
  save={() => (edit ? change(edit) : add())}
  remove={edit ? remove : undefined}
>
  {#if edit}
    <p class="muted">{editing}</p>
  {:else}
    <label>
      Type
      <select bind:value={form.kind} onchange={fixAccounts}>
        {#each Object.entries(FORMS) as [kind, { label }] (kind)}
          <option value={kind}>{label}</option>
        {/each}
      </select>
    </label>
    {#each accountFields.map((key) => ({ key, list: choices(key) })) as { key, list } (key)}
      {#if list.length}
        <label>
          {accountLabels[key]}
          <select bind:value={form[key]}>
            {#each list as account (account.id)}<option value={account.id}>{account.name}</option>{/each}
          </select>
        </label>
      {:else}
        <p>{missing(key)}</p>
      {/if}
    {/each}
  {/if}

  {#if spec.category}
    <label>
      Category
      <select bind:value={form.category}>
        <option value="">Choose a category</option>
        {#each categories as { id, path } (id)}<option value={id}>{path}</option>{/each}
      </select>
    </label>
  {/if}

  {#if spec.shares}
    <div class="pair">
      <label>
        Ticker
        <input bind:value={form.ticker} placeholder="XEQT.TO" autocomplete="off" autocapitalize="characters" />
      </label>
      <label>Quantity <input bind:value={form.quantity} inputmode="decimal" autocomplete="off" /></label>
    </div>
  {/if}

  <AmountField
    label={spec.amountLabel ?? "Amount"}
    bind:money={form.amount}
    {hint}
    fixedCurrency={isConversion && !!edit}
  />
  {#if isConversion}
    <AmountField label="You got" bind:money={form.received} fixedCurrency={!!edit} />
  {/if}

  <label>Date <input type="date" bind:value={form.date} /></label>
  <label>Note (optional) <input bind:value={form.note} autocomplete="off" /></label>
</Dialog>
