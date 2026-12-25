import type { AlertCondition, Instrument, PriceAlert } from "../../api/types";
import { formatPrice } from "../../lib/format";

/**
 * Reads a typed target as a decimal string, or null when it is not one.
 *
 * Rupiah prices have no decimals, so "2.900" and "2,900" both mean 2900.
 * Elsewhere a comma groups thousands and a dot marks decimals.
 */
export function parseTarget(text: string, condition: AlertCondition, currency: string) {
  const whole = condition !== "move" && currency === "IDR";
  const cleaned = text.trim().replace(whole ? /[.,\s]/g : /[,\s]/g, "");
  if (!/^\d+(\.\d+)?$/.test(cleaned) || Number(cleaned) <= 0) return null;
  // A single decimal comma, as in "2,5%", must not turn into 25.
  if (!whole && /,(?!\d{3}(\D|$))/.test(text)) return null;
  return cleaned;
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
