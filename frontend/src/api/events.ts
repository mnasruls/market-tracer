import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { get, send } from "./client";

export type EventKind = "fed" | "bank_indonesia" | "dividend" | "earnings";

/** Dates are calendar dates, such as 2027-01-04, where the event takes place. */
export interface MarketEvent {
  id: number;
  kind: EventKind;
  symbol: string | null;
  date: string;
  /** The exact time, when it is known. */
  at: string | null;
  /** Dividend per share. */
  amount: string | null;
  last_day_to_buy: string | null;
  confirmed: boolean;
  source: string;
  url: string | null;
  own: boolean;
}

export interface Calendar {
  upcoming: MarketEvent[];
  past_dividends: MarketEvent[];
  missing: { kind: EventKind; year: number }[];
}

const HOUR = 3_600_000;

export function eventsQuery(symbol?: string) {
  const search = symbol ? `?symbol=${encodeURIComponent(symbol)}` : "";
  return queryOptions({
    queryKey: ["events", symbol ?? ""],
    queryFn: ({ signal }) => get<Calendar>(`/events${search}`, signal),
    refetchInterval: HOUR,
  });
}

export interface NewEvent {
  kind: "dividend" | "earnings";
  symbol: string;
  date: string;
  amount: string | null;
}

function useEventChange<T>(change: (input: T) => Promise<unknown>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: change,
    onSettled: () => client.invalidateQueries({ queryKey: ["events"] }),
  });
}

export const useAddEvent = () =>
  useEventChange((event: NewEvent) => send("POST", "/events", event));

export const useDeleteEvent = () =>
  useEventChange((id: number) => send("DELETE", `/events/${id}`));
