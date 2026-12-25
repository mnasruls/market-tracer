import type { Candle, CandleSeries, Quote } from "../api/types";

/**
 * Extends a chart with the latest quote so its last candle moves live.
 *
 * Skipped when the quote and the chart measure different things, such as spot
 * gold against futures, because the jump would look like a price move.
 */
export function withLiveCandle(series: CandleSeries, quote: Quote | undefined): Candle[] {
  const last = series.candles.at(-1);
  if (!last || !quote || quote.price_basis !== series.price_basis) return series.candles;

  const quoteTime = Math.floor(Date.parse(quote.as_of) / 1000);
  const steps = Math.floor((quoteTime - last.time) / series.interval_seconds);
  if (steps < 0) return series.candles;

  const price = quote.price;
  if (steps > 0) {
    const time = last.time + steps * series.interval_seconds;
    const next = {
      time,
      open: price,
      high: price,
      low: price,
      close: price,
      volume: "0",
    };
    return [...series.candles, next];
  }
  const value = Number(price);
  const updated = {
    ...last,
    close: price,
    high: value > Number(last.high) ? price : last.high,
    low: value < Number(last.low) ? price : last.low,
  };
  return [...series.candles.slice(0, -1), updated];
}
