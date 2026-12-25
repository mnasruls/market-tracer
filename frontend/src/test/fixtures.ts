import type { Instrument, Market, Quote } from "../api/types";

export function makeQuote(changes: Partial<Quote> = {}): Quote {
  return {
    symbol: "BTC",
    market: "crypto",
    price: "49511.94",
    change: "-236.21",
    change_pct: "-0.475",
    change_basis: "rolling24h",
    day_high: "50704.68",
    day_low: "48201.01",
    volume: "29243.13913",
    converted: null,
    source: "binance",
    price_basis: "spot",
    delayed: false,
    as_of: "2026-12-26T03:00:00Z",
    received_at: "2026-12-26T03:00:00Z",
    status: "live",
    ...changes,
  };
}

const base = { history_basis: "spot" } as const;

export const instruments: Instrument[] = [
  {
    ...base,
    symbol: "BBRI",
    name: "Bank Rakyat Indonesia",
    asset_class: "id_bank",
    market: "idx",
    currency: "IDR",
    unit: "share",
    price_decimals: 0,
  },
  {
    ...base,
    symbol: "BTC",
    name: "Bitcoin",
    asset_class: "crypto",
    market: "crypto",
    currency: "USDT",
    unit: "coin",
    price_decimals: 2,
  },
  {
    symbol: "XAU",
    name: "Gold",
    asset_class: "gold",
    market: "gold",
    currency: "USD",
    unit: "oz",
    price_decimals: 2,
    history_basis: "futures",
  },
];

export const markets: Market[] = [
  {
    market: "idx",
    name: "Indonesia Stock Exchange",
    is_open: false,
    next_change: "2026-12-28T02:00:00Z",
    sessions: [],
  },
];
