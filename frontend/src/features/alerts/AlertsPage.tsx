import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import {
  alertsQuery,
  useDeleteAlert,
  usePauseAlert,
  useTestMessage,
} from "../../api/alerts";
import { instrumentsQuery } from "../../api/client";
import type { AlertEvent, Instrument, PriceAlert } from "../../api/types";
import { LoadError } from "../../components/LoadError";
import { formatAsOf } from "../../lib/format";
import { useNow } from "../../lib/useNow";
import { describe, stateOf } from "./alertText";

const BUTTON =
  "min-h-9 rounded-lg border border-line px-3 text-sm font-medium hover:bg-raised disabled:opacity-50";

const DELIVERY: Record<AlertEvent["delivery"], string> = {
  pending: "Sending to Telegram",
  sent: "Sent to Telegram",
  failed: "Telegram delivery failed",
  skipped: "Shown here only",
};

export function AlertsPage() {
  const alerts = useQuery(alertsQuery);
  const instruments = useQuery(instrumentsQuery);
  const now = useNow();
  if (alerts.isPending || instruments.isPending) {
    return <div role="status" aria-label="Loading alerts" className="min-h-screen" />;
  }
  if (alerts.isError || instruments.isError) {
    return <LoadError what="your alerts" onRetry={() => void alerts.refetch()} />;
  }
  const { alerts: list, events, telegram } = alerts.data;
  return (
    <>
      <title>Alerts | Market Tracer</title>
      <h1 className="mt-2 text-2xl font-semibold">Price alerts</h1>
      <TelegramStatus ready={telegram} />

      <h2 className="mt-8 mb-3 text-lg font-semibold">Your alerts</h2>
      {list.length === 0 ? (
        <p className="rounded-xl border border-line bg-surface p-8 text-center text-muted">
          No alerts yet. Open an asset from{" "}
          <Link to="/" className="text-gold underline">
            all prices
          </Link>{" "}
          and create one there.
        </p>
      ) : (
        <ul className="rounded-xl border border-line bg-surface px-4 sm:px-5">
          {list.map((alert) => {
            const instrument = instruments.data.find(
              (item) => item.symbol === alert.symbol,
            );
            return (
              instrument && (
                <AlertRow key={alert.id} alert={alert} instrument={instrument} />
              )
            );
          })}
        </ul>
      )}

      <h2 className="mt-8 mb-3 text-lg font-semibold">Recent messages</h2>
      {events.length === 0 ? (
        <p className="text-muted">Nothing has fired yet.</p>
      ) : (
        <ul className="rounded-xl border border-line bg-surface px-4 sm:px-5">
          {events.map((event) => (
            <li key={event.id} className="border-b border-line py-3 last:border-b-0">
              <p className="text-sm whitespace-pre-line">{event.message}</p>
              <p className="mt-1 text-xs text-muted">
                {DELIVERY[event.delivery]},{" "}
                <time dateTime={event.created_at}>
                  {formatAsOf(event.created_at, now)}
                </time>
              </p>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function TelegramStatus({ ready }: { ready: boolean }) {
  const test = useTestMessage();
  if (!ready) {
    return (
      <p className="mt-3 rounded-lg border border-gold/50 bg-gold/10 px-4 py-3 text-sm">
        Telegram is not set up, so alerts appear only on this page. The steps are in
        docs/SETUP.md.
      </p>
    );
  }
  return (
    <div className="mt-3 flex flex-wrap items-center gap-3">
      <p className="text-muted">Alerts are sent to your Telegram.</p>
      <button
        type="button"
        className={BUTTON}
        disabled={test.isPending}
        onClick={() => test.mutate()}
      >
        Send a test message
      </button>
      <p role="status" className="text-sm">
        {test.isSuccess && "Sent. Check Telegram."}
        {test.isError && `${test.error.message}.`}
      </p>
    </div>
  );
}

function AlertRow({ alert, instrument }: { alert: PriceAlert; instrument: Instrument }) {
  const pause = usePauseAlert();
  const remove = useDeleteAlert();
  const busy = pause.isPending || remove.isPending;
  const summary = `${instrument.name} ${describe(alert.condition, alert.target, instrument)}`;
  return (
    <li className="flex flex-wrap items-center gap-3 border-b border-line py-3 last:border-b-0">
      <div className="mr-auto min-w-0">
        <p className="font-medium">
          <Link to={`/asset/${alert.symbol}`} className="hover:text-gold">
            {summary}
          </Link>
        </p>
        <p className="text-sm text-muted">
          {stateOf(alert)}
          {alert.note && `. Note: ${alert.note}`}
        </p>
        {(pause.isError || remove.isError) && (
          <p role="alert" className="text-sm">
            That did not work. Try again.
          </p>
        )}
      </div>
      <button
        type="button"
        className={BUTTON}
        disabled={busy}
        aria-label={`${alert.paused ? "Resume" : "Pause"} alert: ${summary}`}
        onClick={() => pause.mutate({ id: alert.id, paused: !alert.paused })}
      >
        {alert.paused ? "Resume" : "Pause"}
      </button>
      <button
        type="button"
        className={BUTTON}
        disabled={busy}
        aria-label={`Delete alert: ${summary}`}
        onClick={() => remove.mutate(alert.id)}
      >
        Delete
      </button>
    </li>
  );
}
