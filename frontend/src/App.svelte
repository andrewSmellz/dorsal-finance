<script lang="ts">
  import Accounts from "./components/Accounts.svelte";
  import AccountForm from "./components/AccountForm.svelte";
  import CategoryForm from "./components/CategoryForm.svelte";
  import TransactionForm from "./components/TransactionForm.svelte";
  import { data, refresh, ui } from "./lib/data.svelte";
  import { route } from "./lib/route.svelte";
  import Account from "./pages/Account.svelte";
  import Categories from "./pages/Categories.svelte";
  import Home from "./pages/Home.svelte";

  void refresh();

  const page = $derived(route.current);
</script>

<header class="top">
  <a class="brand" href="#/">
    <svg viewBox="0 0 32 32" aria-hidden="true"><path d="M4 25C11 23 15 14 23 4c-2 9 0 16 5 21z" /></svg>
    Dorsal
  </a>
  <nav aria-label="Main">
    <a href="#/" aria-current={page.page === "home" ? "page" : undefined}>Transactions</a>
    <a href="#/categories" aria-current={page.page === "categories" ? "page" : undefined}>Categories</a>
  </nav>
  {#if data.accounts.length}
    <button class="primary" type="button" onclick={() => (ui.dialog = { type: "transaction" })}>
      Add transaction
    </button>
  {/if}
</header>

<div class="layout">
  <aside aria-label="Accounts"><Accounts /></aside>
  <main>
    {#if data.status === "loading"}
      <p class="muted">Loading…</p>
    {:else if data.status === "failed"}
      <div class="empty">
        <h1>Your data didn't load</h1>
        <p>{data.error}</p>
        <button type="button" onclick={refresh}>Try again</button>
      </div>
    {:else if page.page === "categories"}
      <Categories />
    {:else if page.page === "account"}
      {#key page.id}<Account id={page.id} />{/key}
    {:else}
      <Home />
    {/if}
  </main>
</div>

{#key ui.dialog}
  {#if ui.dialog?.type === "account"}
    <AccountForm />
  {:else if ui.dialog?.type === "category"}
    <CategoryForm category={ui.dialog.category} />
  {:else if ui.dialog?.type === "transaction"}
    <TransactionForm edit={ui.dialog.edit} kind={ui.dialog.kind} />
  {/if}
{/key}

<div role="status">
  {#if ui.toast}<p class="toast">{ui.toast}</p>{/if}
</div>
