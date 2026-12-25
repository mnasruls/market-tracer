import { describe as group, expect, it } from "vitest";
import type { Instrument, PriceAlert } from "../../api/types";
import { instruments } from "../../test/fixtures";
import { describe, parseTarget, stateOf } from "./alertText";

const find = (symbol: string) =>
  instruments.find((item) => item.symbol === symbol) as Instrument;

group("parseTarget", () => {
  it("reads both Indonesian and English thousands for Rupiah", () => {
    expect(parseTarget("2.900", "below", "IDR")).toBe("2900");
    expect(parseTarget("2,900", "below", "IDR")).toBe("2900");
    expect(parseTarget(" 2900 ", "below", "IDR")).toBe("2900");
  });

  it("keeps decimals elsewhere", () => {
    expect(parseTarget("50,000.5", "above", "USDT")).toBe("50000.5");
    expect(parseTarget("2.5", "move", "IDR")).toBe("2.5");
  });

  it("refuses anything unclear", () => {
    for (const text of ["", "abc", "0", "-5", "1.2.3", "1e5"]) {
      expect(parseTarget(text, "above", "USD"), text).toBeNull();
    }
    expect(parseTarget("2,5", "move", "USD")).toBeNull();
  });
});

it("describes alerts in words", () => {
  expect(describe("below", "2900", find("BBRI"))).toBe("falls to Rp2,900 or lower");
  expect(describe("move", "5", find("BBRI"))).toBe("moves 5% or more in a day");
  expect(describe("move", "2.5", find("BTC"))).toBe("moves 2.5% or more in 24 hours");
});

it("explains the state", () => {
  const alert = { paused: false, disarmed_at: null } as PriceAlert;
  expect(stateOf(alert)).toBe("Watching");
  expect(stateOf({ ...alert, disarmed_at: "2026-12-26T00:00:00Z" })).toContain(
    "move back",
  );
  expect(stateOf({ ...alert, paused: true })).toBe("Paused");
});
