import type { Instrument } from "../../api/types";
import { formatPrice, formatSigned } from "../../lib/format";
import { SHARES_PER_LOT } from "./tradeInput";

const HIDDEN = "••••••";

/** Formats money, or hides it. Percentages stay visible either way. */
export function amounts(hidden: boolean) {
  const guard = (text: string) => (hidden ? HIDDEN : text);
  return {
    rupiah: (value: string) => guard(formatPrice(value, "IDR", 0)),
    signedRupiah: (value: string) => {
      const signed = formatSigned(value, 0);
      return guard(
        /^[+-]/.test(signed) ? `${signed[0]}Rp${signed.slice(1)}` : `Rp${signed}`,
      );
    },
    quantity: (value: string, instrument: Instrument) =>
      guard(formatQuantity(value, instrument)),
    /** A price per share, coin, or gram, in its own currency. */
    price: (value: string, currency: string) => guard(unitPrice(value, currency)),
  };
}

export function unitPrice(value: string, currency: string): string {
  const text = formatPrice(value, currency, currency === "IDR" ? 0 : 2);
  return currency === "USDT" ? `${text} USDT` : text;
}

const number = new Intl.NumberFormat("en-US", { maximumFractionDigits: 8 });

export function formatQuantity(value: string, instrument: Instrument): string {
  const text = number.format(value as Intl.StringNumericLiteral);
  const count = Number(value);
  const plural = (word: string) => `${text} ${word}${count === 1 ? "" : "s"}`;
  if (instrument.market === "gold") return plural("gram");
  if (instrument.market === "crypto") return `${text} ${instrument.symbol}`;
  if (instrument.market !== "idx" || count === 0 || count % SHARES_PER_LOT !== 0)
    return plural("share");
  const lots = count / SHARES_PER_LOT;
  return `${number.format(lots)} ${lots === 1 ? "lot" : "lots"}`;
}
