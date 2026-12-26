import type { MarketId } from "../../api/types";

export const MARKET_LABEL: Record<MarketId, string> = {
  idx: "Indonesia",
  nasdaq: "United States",
  crypto: "Crypto",
  gold: "Gold",
};

export const BUTTON =
  "min-h-9 rounded-lg border border-line px-3 text-sm font-medium hover:bg-raised disabled:cursor-not-allowed disabled:opacity-50";
