import { describe, expect, it } from "vitest";
import { formatPercent } from "../../lib/format";
import { compareSeries } from "./compareSeries";
import { parseSlots, toggleSlot } from "./slots";

const DAY = 86_400;
const series = (symbol: string, points: [number, number][]) => ({
  symbol,
  candles: points.map(([day, close]) => ({ time: day * DAY, close: String(close) })),
});

describe("compareSeries", () => {
  it("starts everything at zero and keeps the last close on closed days", () => {
    const { rows, limitedBy } = compareSeries([
      series("BTC", [
        [1, 90],
        [2, 100],
        [3, 110],
        [4, 120],
        [5, 80],
      ]),
      series("BBRI", [
        [2, 2000],
        [5, 2100],
      ]),
    ]);
    expect(rows.map(({ time }) => time / DAY)).toEqual([2, 3, 4, 5]);
    const pct = (index: number) =>
      rows.map(({ values }) => Number(values[index]?.pct.toFixed(6)));
    expect(pct(0)).toEqual([0, 10, 20, -20]);
    expect(pct(1)).toEqual([0, 0, 0, 5]);
    expect(rows[2]?.values[1]?.close).toBe("2000");
    expect(limitedBy).toBeNull();
  });

  it("uses the last close before the start as the baseline", () => {
    const { rows } = compareSeries([
      series("BBRI", [
        [1, 200],
        [6, 220],
      ]),
      series("BTC", [
        [4, 50],
        [6, 55],
      ]),
    ]);
    expect(rows[0]?.values.map(({ close }) => close)).toEqual(["200", "50"]);
    expect(rows.at(-1)?.values.map(({ pct }) => Math.round(pct))).toEqual([10, 10]);
  });

  it("names an asset with a much shorter history", () => {
    const { rows, limitedBy } = compareSeries([
      series("BTC", [
        [1, 1],
        [500, 2],
      ]),
      series("HYPE", [
        [400, 1],
        [500, 3],
      ]),
    ]);
    expect(limitedBy).toBe("HYPE");
    expect(rows[0]?.time).toBe(400 * DAY);
  });

  it("needs history for every asset", () => {
    expect(compareSeries([series("BTC", [[1, 1]]), series("X", [])]).rows).toEqual([]);
    expect(compareSeries([]).rows).toEqual([]);
  });
});

describe("slots", () => {
  const known = ["BTC", "ETH", "SOL", "XAU", "NVDA"];

  it("keeps the other colors when an asset is removed", () => {
    const slots = toggleSlot(["BTC", "ETH", "SOL"], "ETH");
    expect(slots).toEqual(["BTC", "", "SOL"]);
    expect(toggleSlot(slots, "XAU")).toEqual(["BTC", "XAU", "SOL"]);
  });

  it("holds at most four", () => {
    const full = ["BTC", "ETH", "SOL", "XAU"];
    expect(toggleSlot(full, "NVDA")).toEqual(full);
    expect(parseSlots("BTC,ETH,SOL,XAU,NVDA", known)).toEqual(full);
  });

  it("ignores unknown and repeated assets in a link", () => {
    expect(parseSlots("BTC,<script>,BTC,ETH", known)).toEqual(["BTC", "", "", "ETH"]);
    expect(parseSlots("", known)).toEqual([""]);
    expect(parseSlots(null, known)).toEqual(["BTC", "XAU", "NVDA"]);
  });
});

it("never shows a negative zero", () => {
  expect(formatPercent(-0.001)).toBe("0.00%");
  expect(formatPercent(12.345)).toMatch(/^\+12\.3[45]%$/);
});
