import { api } from "./api";
import type { FormKind } from "./kinds";
import type { Account, Category, Holding, Money, Transaction, Warning } from "./types";

export interface LoadedAccount extends Account {
  balances: Money[];
  holdings: Holding[];
}

type NetWorth =
  | { status: "loading" }
  | { status: "ready"; total: Money }
  | { status: "failed"; message: string };

/** Everything from the server. Changes go to the API and then reload this. */
export const data = $state({
  status: "loading" as "loading" | "ready" | "failed",
  error: "",
  accounts: [] as LoadedAccount[],
  categories: [] as Category[],
  transactions: [] as Transaction[],
  warnings: [] as Warning[],
  netWorth: { status: "loading" } as NetWorth,
});

export type OpenDialog =
  | { type: "account" }
  | { type: "category"; category?: Category }
  | { type: "transaction"; edit?: Transaction; kind?: FormKind };

export const ui = $state({
  dialog: null as OpenDialog | null,
  toast: "",
  /** the account the last transaction went into, to start the next one from */
  lastAccount: null as string | null,
});

export async function refresh(): Promise<void> {
  try {
    const [accounts, categories, transactions, warnings] = await Promise.all([
      api.accounts(),
      api.categories(),
      api.transactions(),
      api.warnings(),
    ]);
    data.accounts = await Promise.all(
      accounts.map(async (account) => {
        const [balances, holdings] = await Promise.all([
          api.balances(account.id),
          api.holdings(account.id),
        ]);
        return {
          ...account,
          balances: balances.length ? balances : [{ value: "0", currency: "CAD" }],
          holdings,
        };
      }),
    );
    Object.assign(data, { categories, transactions, warnings, status: "ready" });
  } catch (e) {
    data.status = "failed";
    data.error = (e as Error).message;
    return;
  }
  void loadNetWorth();
}

let netWorthRequest = 0;
/** Separate from refresh(), because it waits on Yahoo and can fail on its own. */
export async function loadNetWorth(): Promise<void> {
  const request = ++netWorthRequest;
  data.netWorth = { status: "loading" };
  let result: NetWorth;
  try {
    result = { status: "ready", total: await api.netWorth() };
  } catch (e) {
    result = { status: "failed", message: (e as Error).message };
  }
  // ignore this answer if a newer request has started
  if (request === netWorthRequest) data.netWorth = result;
}

let toastTimer: ReturnType<typeof setTimeout>;
export function toast(message: string): void {
  ui.toast = message;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (ui.toast = ""), 4000);
}

export const accountById = (id: string | null | undefined) => data.accounts.find((a) => a.id === id);
export const accountName = (id: string) => accountById(id)?.name ?? "Unknown account";

const categoryById = (id: string | null) => data.categories.find((c) => c.id === id);

/** A category and everything above it, topmost first. */
export function categoryChain(id: string | null): Category[] {
  const chain: Category[] = [];
  for (let c = categoryById(id); c; c = categoryById(c.parent_id)) chain.unshift(c);
  return chain;
}
export const categoryPath = (id: string | null) =>
  categoryChain(id)
    .map((c) => c.name)
    .join(" / ");

/** Options for a category dropdown, sorted by full path. */
export const categoryOptions = (include: (c: Category) => boolean) =>
  data.categories
    .filter(include)
    .map((c) => ({ id: c.id, path: categoryPath(c.id) }))
    .sort((a, b) => a.path.localeCompare(b.path));

export const otherHalf = (t: Transaction) =>
  t.transfer_id
    ? data.transactions.find((o) => o.transfer_id === t.transfer_id && o.id !== t.id)
    : undefined;
