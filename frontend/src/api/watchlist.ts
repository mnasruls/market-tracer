import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { get, send } from "./client";
import type { Instrument, MarketId } from "./types";

export interface FoundAsset {
  /** Identifies the listing when adding it. */
  listing: string;
  ticker: string;
  name: string;
  market: MarketId;
  added: boolean;
}

export function searchQuery(text: string) {
  return queryOptions({
    queryKey: ["watchlist-search", text],
    queryFn: ({ signal }) =>
      get<FoundAsset[]>(`/watchlist/search?${new URLSearchParams({ q: text })}`, signal),
    enabled: text !== "",
    // Each search calls outside sources, so it runs only when asked for.
    staleTime: 5 * 60_000,
    retry: false,
  });
}

function useWatchlistChange<T, R>(change: (input: T) => Promise<R>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: change,
    onSettled: () =>
      // Nearly everything on the page depends on which assets there are.
      client.invalidateQueries({
        predicate: ({ queryKey }) => queryKey[0] !== "watchlist-search",
      }),
  });
}

export const useAddAsset = () =>
  useWatchlistChange(async (listing: string) => {
    const response = await send("POST", "/watchlist", { listing });
    return (await response.json()) as Instrument;
  });

export const useRemoveAsset = () =>
  useWatchlistChange((symbol: string) =>
    send("DELETE", `/watchlist/${encodeURIComponent(symbol)}`),
  );
