import type {
  Account,
  Category,
  Holding,
  Money,
  NewAccount,
  Transaction,
  TransactionEdit,
  Warning,
} from "./types";

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`/api${path}`, {
      method,
      headers: body ? { "content-type": "application/json" } : {},
      body: body ? JSON.stringify(body) : undefined,
    });
  } catch {
    throw new Error("Can't reach the Dorsal server. Check that it's running.");
  }
  const text = await res.text();
  if (!res.ok) throw new Error(errorMessage(res.status, text));
  return (text ? JSON.parse(text) : null) as T;
}

function errorMessage(status: number, text: string): string {
  if (status === 502) return "Yahoo Finance didn't send prices. Try again in a minute.";
  try {
    const message: string = JSON.parse(text).error;
    // IDs mean nothing on screen
    const readable = message.replace(/ [0-9a-f]{8}-[0-9a-f-]{27}/g, "");
    return readable.charAt(0).toUpperCase() + readable.slice(1);
  } catch {
    return `The server returned an error (${status}).`;
  }
}

export const api = {
  accounts: () => request<Account[]>("GET", "/accounts"),
  addAccount: (account: NewAccount) => request<Account>("POST", "/accounts", account),
  balances: (id: string) => request<Money[]>("GET", `/accounts/${id}/balances`),
  holdings: (id: string) => request<Holding[]>("GET", `/accounts/${id}/holdings`),

  categories: () => request<Category[]>("GET", "/categories?include_archived=true"),
  addCategory: (name: string, parent_id: string | null) =>
    request<Category>("POST", "/categories", { name, parent_id }),
  renameCategory: (id: string, name: string) =>
    request<Category>("PUT", `/categories/${id}/name`, { name }),
  moveCategory: (id: string, parent_id: string | null) =>
    request<Category>("PUT", `/categories/${id}/parent`, { parent_id }),
  archiveCategory: (id: string, archived: boolean) =>
    request<Category>("PUT", `/categories/${id}/archived`, { archived }),
  deleteCategory: (id: string) => request<null>("DELETE", `/categories/${id}`),

  transactions: () => request<Transaction[]>("GET", "/transactions"),
  /** `route` is the last part of the URL, like "buy" or "cash-flow". */
  addTransaction: (route: string, body: object) =>
    request<unknown>("POST", `/transactions/${route}`, body),
  editTransaction: (id: string, edit: TransactionEdit) =>
    request<Transaction>("PUT", `/transactions/${id}`, edit),
  deleteTransaction: (id: string) => request<null>("DELETE", `/transactions/${id}`),

  warnings: () => request<Warning[]>("GET", "/warnings"),
  netWorth: () => request<Money>("GET", "/net-worth"),
};
