import type { AlertCondition, Instrument, PriceAlert } from "../../api/types";
import { formatPrice } from "../../lib/format";
import { parsePositive } from "../../lib/number";

/** Reads a typed price or percentage, or null when it is unclear. */
export function parseTarget(text: string, condition: AlertCondition, currency: string) {
  return parsePositive(text, condition !== "move" && currency === "IDR");
}

export function describe(
  condition: AlertCondition,
  target: string,
  instrument: Instrument,
): string {
  if (condition === "move") {
    const window = instrument.market === "crypto" ? "in 24 hours" : "in a day";
    return `moves ${Number(target)}% or more ${window}`;
  }
  const price = formatPrice(target, instrument.currency, instrument.price_decimals);
  return condition === "above"
    ? `rises to ${price} or higher`
    : `falls to ${price} or lower`;
}

export function stateOf(alert: PriceAlert): string {
  if (alert.paused) return "Paused";
  return alert.disarmed_at ? "Waiting for the price to move back" : "Watching";
}
