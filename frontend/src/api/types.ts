export type AssetClass = "id_bank" | "id_stock" | "us_stock" | "crypto" | "gold";
export type MarketId = "idx" | "nasdaq" | "crypto" | "gold";
export type Status = "live" | "delayed" | "closed" | "stale";
export type Source = "binance" | "hyperliquid" | "yahoo" | "gold_api";
export type ChangeBasis = "previous_close" | "rolling24h" | "futures_previous_close";

export interface Instrument {
  symbol: string;
  name: string;
  asset_class: AssetClass;
  market: MarketId;
  currency: string;
  unit: string;
  price_decimals: number;
  history_basis: "spot" | "futures";
}

/** Prices are decimal strings. Convert to numbers only for drawing. */
export interface Quote {
  symbol: string;
  market: MarketId;
  price: string;
  change: string | null;
  change_pct: string | null;
  change_basis: ChangeBasis;
  day_high: string | null;
  day_low: string | null;
  volume: string | null;
  converted: { price: string; currency: string; unit: string; rate: string } | null;
  source: Source;
  price_basis: "spot" | "perpetual";
  delayed: boolean;
  as_of: string;
  received_at: string;
  status: Status;
}

export interface Market {
  market: MarketId;
  name: string;
  is_open: boolean;
  next_change: string | null;
  sessions: { open: string; close: string }[];
}

export const RANGES = ["1d", "1w", "1m", "1y", "5y"] as const;
export type Range = (typeof RANGES)[number];

export interface Candle {
  time: number;
  open: string;
  high: string;
  low: string;
  close: string;
  volume: string;
}

export interface CandleSeries {
  symbol: string;
  range: Range;
  interval_seconds: number;
  source: Source;
  price_basis: "spot" | "futures";
  candles: Candle[];
}

export type Lean = "up" | "down" | "mixed";

export interface Outlook {
  lean: Lean;
  horizon_days: number;
  as_of: string;
  close: string;
  signals: { name: string; vote: Lean; reason: string }[];
  range_low: string;
  range_high: string;
  support: string;
  resistance: string;
  track_record: {
    cases: number;
    rose_pct: number;
    usual_rose_pct: number;
    range_held_pct: number;
  } | null;
}

export interface OutlookResponse {
  symbol: string;
  price_basis: "spot" | "futures";
  outlook: Outlook | null;
}

export type Topic =
  | "quantum"
  | "security"
  | "regulation"
  | "rates"
  | "earnings"
  | "flows"
  | "geopolitics"
  | "technology";

export interface Story {
  title: string;
  url: string;
  publisher: string;
  topics: Topic[];
  symbols: string[];
  published_at: string;
}

export type AlertCondition = "above" | "below" | "move";

export interface PriceAlert {
  id: number;
  symbol: string;
  condition: AlertCondition;
  /** A price, or a percentage for "move". */
  target: string;
  note: string;
  paused: boolean;
  /** Set while the condition is already reported and must first reverse. */
  disarmed_at: string | null;
  created_at: string;
}

export interface AlertEvent {
  id: number;
  /** Null for reminders that concern no single asset. */
  symbol: string | null;
  message: string;
  delivery: "pending" | "sent" | "failed" | "skipped";
  created_at: string;
}

export interface AlertsView {
  telegram: boolean;
  alerts: PriceAlert[];
  events: AlertEvent[];
}
