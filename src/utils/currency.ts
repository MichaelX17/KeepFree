const CURRENCY_SYMBOLS: Record<string, string> = {
  USD: "$",
  "$": "$",
  EUR: "€",
  "€": "€",
  GBP: "£",
  "£": "£",
  JPY: "¥",
  "¥": "¥",
};

export function formatPrice(amount: number, currency: string | null): string {
  const code = (currency ?? "USD").trim();
  const sym = CURRENCY_SYMBOLS[code.toUpperCase()] ?? CURRENCY_SYMBOLS[code];
  if (sym) {
    return `${sym}${amount.toFixed(2)}`;
  }
  return `${code} ${amount.toFixed(2)}`;
}
