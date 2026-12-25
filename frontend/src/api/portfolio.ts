import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { get, send } from "./client";
import type { Status } from "./types";

export type Side = "buy" | "sell";

export interface NewTrade {
  symbol: string;
  side: Side;
  /** Shares, coins, or grams of gold. */
  quantity: string;
  price: string;
  currency: string;
  fee: string;
  usd_idr: string | null;
  /** A calendar date, such as 2026-12-26. */
  traded_on: string;
}

export interface Transaction extends NewTrade {
  id: number;
  amount: string;
}

export interface Valuation {
  value: string;
  price_native: string;
  unrealized: string;
  unrealized_pct: string | null;
  price_gain: string;
  currency_gain: string;
  latest_change: string | null;
  share_pct: string;
  status: Status;
  as_of: string;
}

/** Amounts are in Rupiah unless named `native`. */
export interface Holding {
  symbol: string;
  quantity: string;
  cost: string;
  average_cost_native: string | null;
  realized: string;
  valuation: Valuation | null;
}

export interface Portfolio {
  totals: {
    value: string;
    cost: string;
    unrealized: string;
    unrealized_pct: string | null;
    realized: string;
    latest_change: string;
    unpriced: string[];
  };
  holdings: Holding[];
  rate: { usd_idr: string; received_at: string; status: Status } | null;
  transactions: Transaction[];
}

export const EXPORT_URL = "/api/v1/portfolio/export";

/** Calculated on the server with exact decimals, so it is polled. */
export const portfolioQuery = queryOptions({
  queryKey: ["portfolio"],
  queryFn: ({ signal }) => get<Portfolio>("/portfolio", signal),
  refetchInterval: 5_000,
});

export function pastRateQuery(date: string) {
  return queryOptions({
    queryKey: ["past-rate", date],
    queryFn: ({ signal }) =>
      get<{ usd_idr: string }>(
        `/portfolio/rate?date=${encodeURIComponent(date)}`,
        signal,
      ),
    staleTime: Infinity,
    retry: 1,
  });
}

function usePortfolioChange<T, R>(change: (input: T) => Promise<R>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: change,
    onSettled: () => client.invalidateQueries({ queryKey: portfolioQuery.queryKey }),
  });
}

export const useAddTrade = () =>
  usePortfolioChange((trade: NewTrade) => send("POST", "/portfolio/transactions", trade));

export const useDeleteTrade = () =>
  usePortfolioChange((id: number) => send("DELETE", `/portfolio/transactions/${id}`));

export const useImport = () =>
  usePortfolioChange(
    async (file: File) =>
      (await send("POST", "/portfolio/import", await file.text())).json() as Promise<{
        added: number;
        already_recorded: number;
      }>,
  );
