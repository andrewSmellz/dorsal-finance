import type { AccountKind, TransactionKind } from "./types";

export const ACCOUNT_KINDS: Record<AccountKind, string> = {
  chequing: "Chequing",
  saving: "Savings",
  cash: "Physical cash",
  tfsa: "TFSA",
  rrsp: "RRSP",
  fhsa: "FHSA",
  unregistered: "Non-registered",
  credit_card: "Credit card",
  loan: "Loan or mortgage",
};

export const INVESTMENTS: AccountKind[] = ["tfsa", "rrsp", "fhsa", "unregistered"];
export const LIABILITIES: AccountKind[] = ["credit_card", "loan"];

export const ACCOUNT_GROUPS: { title: string; kinds: AccountKind[] }[] = [
  { title: "Cash", kinds: ["chequing", "saving", "cash"] },
  { title: "Investments", kinds: INVESTMENTS },
  { title: "Owed", kinds: LIABILITIES },
];

/** What the add and edit form asks for. The two halves of a pair are one kind here. */
export type FormKind =
  | Exclude<TransactionKind, "transfer_in" | "transfer_out" | "convert_in" | "convert_out">
  | "transfer"
  | "conversion";

interface FormSpec {
  label: string;
  /** which accounts to ask for: any one, an investment account, or a from and a to */
  accounts: "one" | "investment" | "two";
  /** the side that has to be a physical cash account */
  cashSide?: "from" | "to";
  category?: boolean;
  shares?: boolean;
  amountLabel?: string;
}

export const FORMS: Record<FormKind, FormSpec> = {
  expense: { label: "Expense", accounts: "one", category: true },
  income: { label: "Income", accounts: "one" },
  transfer: { label: "Transfer between accounts", accounts: "two" },
  buy: { label: "Buy shares", accounts: "investment", shares: true, amountLabel: "Total paid" },
  sell: { label: "Sell shares", accounts: "investment", shares: true, amountLabel: "Total received" },
  dividend: { label: "Dividend", accounts: "one" },
  interest: { label: "Interest", accounts: "one" },
  refund: { label: "Refund", accounts: "one", category: true },
  withdrawal: { label: "Cash withdrawal", accounts: "two", cashSide: "to" },
  deposit: { label: "Cash deposit", accounts: "two", cashSide: "from" },
  conversion: { label: "Currency conversion", accounts: "one", amountLabel: "You gave" },
  opening_balance: { label: "Opening balance", accounts: "one" },
  opening_position: {
    label: "Shares already held",
    accounts: "investment",
    shares: true,
    amountLabel: "What you paid for them",
  },
};

export function formKind(kind: TransactionKind): FormKind {
  switch (kind) {
    case "transfer_in":
    case "transfer_out":
      return "transfer";
    case "convert_in":
    case "convert_out":
      return "conversion";
    default:
      return kind;
  }
}

const OUTGOING: TransactionKind[] = ["withdrawal", "expense", "buy", "transfer_out", "convert_out"];
export const isOutgoing = (kind: TransactionKind) => OUTGOING.includes(kind);

const INCOMING_HALVES: TransactionKind[] = ["transfer_in", "convert_in", "deposit"];
export const isIncomingHalf = (kind: TransactionKind) => INCOMING_HALVES.includes(kind);
