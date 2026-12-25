import type { MarketEvent } from "../../api/events";
import type { Candle } from "../../api/types";

const DAY = 86_400;

/**
 * Finds the candle each dividend falls in. Daily and longer candles start at
 * midnight UTC of their first date. For shorter ones, the first candle of that
 * date is used; IDX and Nasdaq sessions never cross midnight UTC.
 */
export function dividendsByCandle(
  candles: Candle[],
  intervalSeconds: number,
  dividends: MarketEvent[],
): Map<number, MarketEvent> {
  const found = new Map<number, MarketEvent>();
  const span = Math.max(intervalSeconds, DAY);
  for (const dividend of dividends) {
    const day = Date.parse(dividend.date) / 1000;
    const candle = candles.find(({ time }) =>
      intervalSeconds >= DAY
        ? time <= day && day < time + span
        : time >= day && time < day + DAY,
    );
    if (candle) found.set(candle.time, dividend);
  }
  return found;
}
