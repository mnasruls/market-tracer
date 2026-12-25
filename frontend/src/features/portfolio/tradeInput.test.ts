import { describe, expect, it } from "vitest";
import type { Instrument } from "../../api/types";
import { localDate } from "../../lib/date";
import { instruments } from "../../test/fixtures";
import { amounts, formatQuantity, unitPrice } from "./amounts";
import { currenciesOf, readTrade, type TradeInput } from "./tradeInput";

const find = (symbol: string) =>
  instruments.find((item) => item.symbol === symbol) as Instrument;

const input: TradeInput = {
  side: "buy",
  quantity: "5",
  unit: "lot",
  price: "2.900",
  currency: "IDR",
  fee: "",
  rate: "",
  date: "2026-12-26",
};

describe("readTrade", () => {
  it("turns lots into shares", () => {
    expect(readTrade(input, find("BBRI"))).toEqual({
      trade: {
        symbol: "BBRI",
        side: "buy",
        quantity: "500",
        price: "2900",
        currency: "IDR",
        fee: "0",
        usd_idr: null,
        traded_on: "2026-12-26",
      },
    });
  });

  it("needs an exchange rate for assets priced in dollars", () => {
    const crypto: TradeInput = {
      ...input,
      unit: "coin",
      quantity: "0.5",
      price: "800,000,000",
    };
    expect(readTrade(crypto, find("BTC"))).toEqual({ invalid: ["rate"] });
    const result = readTrade({ ...crypto, rate: "16.500" }, find("BTC"));
    expect(result).toMatchObject({ trade: { quantity: "0.5", usd_idr: "16500" } });
  });

  it("names every unclear field", () => {
    const bad = { ...input, quantity: "0.5", price: "2900.50", fee: "x", date: "" };
    expect(readTrade(bad, find("BBRI"))).toEqual({
      invalid: ["quantity", "price", "fee", "date"],
    });
  });
});

it("offers Rupiah and the asset's own currency", () => {
  expect(currenciesOf(find("BBRI"))).toEqual(["IDR"]);
  expect(currenciesOf(find("XAU"))).toEqual(["IDR", "USD"]);
});

it("uses the viewer's own date", () => {
  // 18:00 UTC is already the next day in Jakarta, where the tests run.
  expect(localDate(new Date("2026-12-25T18:00:00Z"))).toBe("2026-12-26");
});

it("formats quantities in familiar units", () => {
  expect(formatQuantity("500", find("BBRI"))).toBe("5 lots");
  expect(formatQuantity("150", find("BBRI"))).toBe("150 shares");
  expect(formatQuantity("0.12345678", find("BTC"))).toBe("0.12345678 BTC");
  expect(formatQuantity("1", find("XAU"))).toBe("1 gram");
  expect(unitPrice("50000", "USDT")).toBe("50,000.00 USDT");
});

it("signs and hides amounts", () => {
  expect(amounts(false).signedRupiah("-1250.4")).toBe("-Rp1,250");
  expect(amounts(false).signedRupiah("1250")).toBe("+Rp1,250");
  expect(amounts(false).signedRupiah("0")).toBe("Rp0");
  const hidden = amounts(true);
  for (const text of [
    hidden.rupiah("1250"),
    hidden.signedRupiah("-1250"),
    hidden.quantity("500", find("BBRI")),
    hidden.price("2900", "IDR"),
  ]) {
    expect(text).not.toMatch(/[\d+-]/);
  }
});
