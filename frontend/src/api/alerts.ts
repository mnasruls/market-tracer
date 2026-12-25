import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { API_BASE, get } from "./client";
import type { AlertCondition, AlertsView, PriceAlert } from "./types";

/** Whether this server has personal features, such as alerts, switched on. */
export const featuresQuery = queryOptions({
  queryKey: ["features"],
  queryFn: ({ signal }) => get<{ personal: boolean }>("/features", signal),
  staleTime: Infinity,
});

export const alertsQuery = queryOptions({
  queryKey: ["alerts"],
  queryFn: ({ signal }) => get<AlertsView>("/alerts", signal),
  refetchInterval: 15_000,
});

async function send(method: string, path: string, body?: object): Promise<Response> {
  const response = await fetch(`${API_BASE}/alerts${path}`, {
    method,
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  if (!response.ok) {
    const reply = (await response.json().catch(() => null)) as { error?: string } | null;
    throw new Error(reply?.error ?? `Request failed with status ${response.status}`);
  }
  return response;
}

export interface NewAlert {
  symbol: string;
  condition: AlertCondition;
  target: string;
  note: string;
}

function useAlertChange<T, R>(change: (input: T) => Promise<R>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: change,
    onSettled: () => client.invalidateQueries({ queryKey: alertsQuery.queryKey }),
  });
}

export const useCreateAlert = () =>
  useAlertChange(
    async (alert: NewAlert) =>
      (await send("POST", "", alert)).json() as Promise<PriceAlert>,
  );

export const usePauseAlert = () =>
  useAlertChange(({ id, paused }: { id: number; paused: boolean }) =>
    send("PATCH", `/${id}`, { paused }),
  );

export const useDeleteAlert = () =>
  useAlertChange((id: number) => send("DELETE", `/${id}`));

export const useTestMessage = () =>
  useMutation({ mutationFn: () => send("POST", "/test") });
