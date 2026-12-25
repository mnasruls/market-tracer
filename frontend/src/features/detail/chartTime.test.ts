import { expect, it } from "vitest";
import { chartTime, formatCandleTime } from "./chartTime";

const midnight = Date.parse("2026-12-23T00:00:00Z") / 1000;

it("shifts intraday candles to local time", () => {
  expect(chartTime(midnight, 300)).toBe(midnight + 7 * 3600);
  expect(formatCandleTime(midnight, 300)).toMatch(/^23 Dec,? 07:00$/);
});

it("keeps the calendar date of daily candles", () => {
  expect(chartTime(midnight, 86_400)).toBe(midnight);
  expect(formatCandleTime(midnight, 86_400)).toBe("23 Dec 2026");
});
