import { queryOptions } from "@tanstack/react-query";
import { get } from "./client";

/** A headline, or a scheduled event, that a text relies on. */
export interface SummarySource {
  title: string;
  publisher: string;
  url: string | null;
}

export interface SummaryText {
  text: string;
  sources: SummarySource[];
}

export interface SummaryAsset {
  symbol: string;
  name: string;
  /** The trading day that the numbers are about. */
  date: string;
  close: string;
  change_pct: string;
  price_basis: string;
  note: SummaryText | null;
}

export interface Summary {
  day: string;
  created_at: string;
  overview: SummaryText | null;
  assets: SummaryAsset[];
  coming_up: SummaryText | null;
}

/** Null when no summary was written today or yesterday. */
export const summaryQuery = queryOptions({
  queryKey: ["summary"],
  queryFn: ({ signal }) => get<Summary | null>("/summary", signal),
  refetchInterval: 15 * 60_000,
});
