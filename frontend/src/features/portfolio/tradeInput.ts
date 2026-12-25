import type { Instrument } from "../../api/types";
import type { NewTrade, Side } from "../../api/portfolio";
import { parseNumber, parsePositive } from "../../lib/number";

export const SHARES_PER_LOT = 100;

export type Unit = "lot" | "share" | "coin" | "gram";

export function unitsOf(instrument: Instrument): Unit[] {
  if (instrument.market === "idx") return ["lot", "share"];
  if (instrument.market === "gold") return ["gram"];
  return [instrument.market === "crypto" ? "coin" : "share"];
}

/** Rupiah first, because that is how most local purchases are paid. */
export function currenciesOf(instrument: Instrument): string[] {
  return instrument.currency === "IDR" ? ["IDR"] : ["IDR", instrument.currency];
}

/** Today's calendar date where the viewer is. */
export function localDate(now: Date): string {
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

export interface TradeInput {
  side: Side;
  quantity: string;
  unit: Unit;
  price: string;
  currency: string;
  fee: string;
  rate: string;
  date: string;
}

type Field = "quantity" | "price" | "fee" | "rate" | "date";

/** Checks what was typed. Returns the trade, or the fields that need fixing. */
export function readTrade(
  input: TradeInput,
  instrument: Instrument,
): { trade: NewTrade } | { invalid: Field[] } {
  const rupiah = input.currency === "IDR";
  const foreign = instrument.currency !== "IDR";
  const typed = parsePositive(input.quantity, instrument.market === "idx");
  // Two zeros instead of a multiplication, so no precision is lost.
  const quantity = typed && input.unit === "lot" ? `${typed}00` : typed;
  const price = parsePositive(input.price, rupiah);
  const fee = input.fee.trim() === "" ? "0" : parseNumber(input.fee, rupiah);
  const rate = foreign ? parsePositive(input.rate, true) : null;
  const invalid: Field[] = [];
  if (!quantity) invalid.push("quantity");
  if (!price) invalid.push("price");
  if (fee === null) invalid.push("fee");
  if (foreign && !rate) invalid.push("rate");
  if (!input.date) invalid.push("date");
  if (!quantity || !price || fee === null || invalid.length > 0) return { invalid };
  return {
    trade: {
      symbol: instrument.symbol,
      side: input.side,
      quantity,
      price,
      currency: input.currency,
      fee,
      usd_idr: rate,
      traded_on: input.date,
    },
  };
}
