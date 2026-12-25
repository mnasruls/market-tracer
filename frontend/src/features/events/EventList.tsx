import { useState } from "react";
import { Link } from "react-router";
import { useDeleteEvent, type Calendar, type MarketEvent } from "../../api/events";
import type { Instrument } from "../../api/types";
import { useNow } from "../../lib/useNow";
import {
  CALENDAR_NAME,
  detailsOf,
  formatDistance,
  formatWhen,
  titleOf,
} from "./eventText";

/** An asset's page shows more, so that a date just added is not hidden. */
const SHOWN = { dashboard: 4, asset: 12 };

/** Upcoming dates as cards, soonest first. */
export function EventList(props: {
  calendar: Calendar;
  instruments: Instrument[];
  /** Links to the asset, unless the list is already on its page. */
  linkAssets?: boolean;
}) {
  const { calendar, instruments, linkAssets = false } = props;
  const few = linkAssets ? SHOWN.dashboard : SHOWN.asset;
  const [all, setAll] = useState(false);
  const { upcoming, missing } = calendar;
  return (
    <>
      {upcoming.length === 0 ? (
        <p className="text-muted">No known dates in the next four months.</p>
      ) : (
        <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {upcoming.slice(0, all ? undefined : few).map((event) => (
            <EventCard
              key={event.id}
              event={event}
              instrument={instruments.find((item) => item.symbol === event.symbol)}
              linkAsset={linkAssets}
            />
          ))}
        </ul>
      )}
      {upcoming.length > few && (
        <button
          type="button"
          onClick={() => setAll(!all)}
          className="mt-3 min-h-9 rounded-lg border border-line px-3 text-sm font-medium hover:bg-raised"
        >
          {all ? "Show fewer" : `Show ${upcoming.length - few} more`}
        </button>
      )}
      {missing.length > 0 && (
        <p className="mt-3 rounded-lg border border-gold/50 bg-gold/10 px-4 py-3 text-sm">
          Dates are missing from this calendar:{" "}
          {missing.map(({ kind, year }) => `${CALENDAR_NAME[kind]} ${year}`).join(", ")}.
        </p>
      )}
    </>
  );
}

function EventCard(props: {
  event: MarketEvent;
  instrument: Instrument | undefined;
  linkAsset: boolean;
}) {
  const { event, instrument, linkAsset } = props;
  const now = useNow();
  const remove = useDeleteEvent();
  const title = titleOf(event, instrument);
  return (
    <li className="flex flex-col rounded-xl border border-line bg-surface p-4">
      <p className="flex justify-between gap-3 text-sm">
        <time dateTime={event.at ?? event.date} className="font-medium text-gold">
          {formatWhen(event)}
        </time>
        <span className="text-muted">{formatDistance(event, now)}</span>
      </p>
      <p className="mt-2 font-medium">
        {linkAsset && event.symbol ? (
          <Link to={`/asset/${event.symbol}`} className="hover:text-gold">
            {title}
          </Link>
        ) : (
          title
        )}
      </p>
      {detailsOf(event, instrument).map((detail) => (
        <p key={detail} className="mt-1 text-sm text-muted">
          {detail}
        </p>
      ))}
      <p className="mt-auto pt-3 text-xs text-muted">
        {event.url ? (
          <a
            href={event.url}
            target="_blank"
            rel="noopener noreferrer"
            className="underline hover:text-ink"
          >
            {event.source}
          </a>
        ) : (
          event.source
        )}
        {event.own && (
          <button
            type="button"
            disabled={remove.isPending}
            onClick={() => remove.mutate(event.id)}
            aria-label={`Delete ${title}`}
            className="ml-3 underline hover:text-ink"
          >
            Delete
          </button>
        )}
      </p>
      {remove.isError && (
        <p role="alert" className="mt-1 text-sm">
          Could not delete it: {remove.error.message}.
        </p>
      )}
    </li>
  );
}
