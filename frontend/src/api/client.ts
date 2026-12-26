import { queryOptions } from "@tanstack/react-query";
import type {
  AssetClass,
  CandleSeries,
  Instrument,
  Market,
  OutlookResponse,
  Range,
  Story,
} from "./types";

export const API_BASE = "/api/v1";

export async function get<T>(path: string, signal: AbortSignal): Promise<T> {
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
  // The list can change in another tab or on another device.
  staleTime: MINUTE,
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

export function outlookQuery(symbol: string) {
  return queryOptions({
    queryKey: ["outlook", symbol],
    queryFn: ({ signal }) =>
      get<OutlookResponse>(`/instruments/${encodeURIComponent(symbol)}/outlook`, signal),
    refetchInterval: 15 * MINUTE,
  });
}

/** Every stored story about one asset, for marking its chart. */
export function assetNewsQuery(symbol: string) {
  return queryOptions({
    queryKey: ["asset-news", symbol],
    queryFn: ({ signal }) =>
      get<Story[]>(`/instruments/${encodeURIComponent(symbol)}/news`, signal),
    refetchInterval: 15 * MINUTE,
  });
}

/** Which stories to show: one asset, one asset class, or everything. */
export type NewsFilter = { symbol: string } | { asset_class: AssetClass } | null;

export function newsQuery(filter: NewsFilter) {
  const search = filter ? `?${new URLSearchParams(filter)}` : "";
  return queryOptions({
    queryKey: ["news", search],
    queryFn: ({ signal }) => get<Story[]>(`/news${search}`, signal),
    refetchInterval: 15 * MINUTE,
  });
}

/** Sends a change and returns the reply, or throws the server's explanation. */
export async function send(
  method: string,
  path: string,
  body?: object | string,
): Promise<Response> {
  const text = typeof body === "string";
  const response = await fetch(`${API_BASE}${path}`, {
    method,
    headers: body
      ? { "Content-Type": text ? "text/csv" : "application/json" }
      : undefined,
    body: text ? body : body && JSON.stringify(body),
  });
  if (!response.ok) {
    const reply = (await response.json().catch(() => null)) as { error?: string } | null;
    throw new Error(reply?.error ?? `Request failed with status ${response.status}`);
  }
  return response;
}
