import { describe, expect, it } from "vitest";
import type { CandleSeries } from "../api/types";
import { makeQuote } from "../test/fixtures";
import { withLiveCandle } from "./liveCandle";

const start = Date.parse("2026-12-26T03:00:00Z") / 1000;
const series: CandleSeries = {
  symbol: "BTC",
  range: "1d",
  interval_seconds: 300,
  source: "binance",
  price_basis: "spot",
  candles: [
    { time: start, open: "100", high: "110", low: "90", close: "105", volume: "7" },
  ],
};

describe("withLiveCandle", () => {
  it("moves the close and stretches the range within the same period", () => {
    const quote = makeQuote({ price: "115", as_of: "2026-12-26T03:04:59Z" });
    expect(withLiveCandle(series, quote)).toEqual([
      { time: start, open: "100", high: "115", low: "90", close: "115", volume: "7" },
    ]);
  });

  it("compares prices as numbers, not text", () => {
    const quote = makeQuote({ price: "99", as_of: "2026-12-26T03:01:00Z" });
    expect(withLiveCandle(series, quote)[0]).toMatchObject({ high: "110", low: "90" });
  });

  it("starts a new candle on the next period", () => {
    const quote = makeQuote({ price: "106", as_of: "2026-12-26T03:11:00Z" });
    const candles = withLiveCandle(series, quote);
    expect(candles).toHaveLength(2);
    expect(candles[1]).toMatchObject({ time: start + 600, open: "106", close: "106" });
  });

  it("ignores quotes on another basis, older quotes, and missing data", () => {
    const perpetual = makeQuote({ price_basis: "perpetual" });
    const older = makeQuote({ as_of: "2026-12-26T02:59:00Z" });
    expect(withLiveCandle(series, perpetual)).toBe(series.candles);
    expect(withLiveCandle({ ...series, price_basis: "futures" }, makeQuote())).toBe(
      series.candles,
    );
    expect(withLiveCandle(series, older)).toBe(series.candles);
    expect(withLiveCandle(series, undefined)).toBe(series.candles);
    expect(withLiveCandle({ ...series, candles: [] }, makeQuote())).toEqual([]);
  });
});
