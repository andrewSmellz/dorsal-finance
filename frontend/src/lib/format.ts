import type { Money } from "./types";

export function money({ value, currency }: Money): string {
  const format = new Intl.NumberFormat("en-CA", { style: "currency", currency });
  // a string is formatted exactly, without going through a float
  return format.format(value as Intl.StringNumericLiteral);
}

export const negate = (m: Money): Money => ({
  ...m,
  value: m.value.startsWith("-") ? m.value.slice(1) : `-${m.value}`,
});

/** Checks a typed number and returns it as the API expects it. */
export function parseNumber(raw: string, label: string): string {
  let text = raw.trim();
  if (/^-?\d{1,3}(,\d{3})+(\.\d+)?$/.test(text)) text = text.replaceAll(",", "");
  if (!/^-?(\d+(\.\d+)?|\.\d+)$/.test(text)) {
    throw new Error(`${label} needs to be a number, like 1234.56.`);
  }
  return text.replace(/^(-?)\./, "$10.");
}

/** Today where the user is. toISOString() would give tomorrow in the evening. */
export function today(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function showDate(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(y, m - 1, d).toLocaleDateString("en-CA", {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}
