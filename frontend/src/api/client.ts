import { queryOptions } from "@tanstack/react-query";
import type { CandleSeries, Instrument, Market, Range } from "./types";

export const API_BASE = "/api/v1";

async function get<T>(path: string, signal: AbortSignal): Promise<T> {
  const response = await fetch(`${API_BASE}${path}`, { signal });
  if (!response.ok) {
    throw new Error(`Request failed with status ${response.status}`);
  }
  return (await response.json()) as T;
}

const MINUTE = 60_000;

export const instrumentsQuery = queryOptions({
  queryKey: ["instruments"],
  queryFn: ({ signal }) => get<Instrument[]>("/instruments", signal),
  staleTime: Infinity,
});

export const marketsQuery = queryOptions({
  queryKey: ["markets"],
  queryFn: ({ signal }) => get<Market[]>("/markets", signal),
  refetchInterval: MINUTE,
});

export const sparklinesQuery = queryOptions({
  queryKey: ["sparklines"],
  queryFn: ({ signal }) => get<Record<string, string[]>>("/sparklines", signal),
  refetchInterval: MINUTE,
});

export function candlesQuery(symbol: string, range: Range) {
  return queryOptions({
    queryKey: ["candles", symbol, range],
    queryFn: ({ signal }) =>
      get<CandleSeries>(
        `/instruments/${encodeURIComponent(symbol)}/candles?range=${range}`,
        signal,
      ),
    refetchInterval: range === "1d" ? MINUTE : 5 * MINUTE,
  });
}
