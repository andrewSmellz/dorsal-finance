// The JSON that dorsal-web sends and takes.

/** Amounts are strings everywhere: turning them into numbers would lose digits. */
export interface Money {
  value: string;
  currency: string;
}

export type AccountKind =
  | "chequing"
  | "saving"
  | "cash"
  | "tfsa"
  | "rrsp"
  | "fhsa"
  | "unregistered"
  | "credit_card"
  | "loan";

export interface NewAccount {
  name: string;
  kind: AccountKind;
  allow_negative: boolean;
}

export interface Account extends NewAccount {
  id: string;
}

export interface Holding {
  ticker: string;
  quantity: string;
  cost_basis: Money;
}

export interface Category {
  id: string;
  parent_id: string | null;
  name: string;
  archived: boolean;
}

export type TransactionKind =
  | "deposit"
  | "withdrawal"
  | "income"
  | "expense"
  | "refund"
  | "opening_balance"
  | "opening_position"
  | "buy"
  | "sell"
  | "dividend"
  | "interest"
  | "transfer_out"
  | "transfer_in"
  | "convert_out"
  | "convert_in";

export interface Position {
  ticker: string;
  quantity: string;
}

export interface Transaction {
  id: string;
  /** Shared by the two halves of a transfer, conversion, withdrawal or deposit. */
  transfer_id: string | null;
  account_id: string;
  kind: TransactionKind;
  category_id: string | null;
  amount: Money;
  position: Position | null;
  occurred_on: string;
  created_at: string;
  note: string | null;
}

export interface TransactionEdit {
  amount: Money;
  category_id: string | null;
  position: Position | null;
  occurred_on: string;
  note: string | null;
}

export interface Warning {
  account_id: string;
  kind: "negative_cash" | "oversold" | "currency_conflict";
  currency: string | null;
  ticker: string | null;
  occurred_on: string;
  detail: string;
}
