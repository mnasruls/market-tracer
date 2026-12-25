import type { EventKind, MarketEvent } from "../../api/events";
import type { Instrument } from "../../api/types";
import { formatPrice } from "../../lib/format";

export const CALENDAR_NAME: Record<EventKind, string> = {
  fed: "Federal Reserve",
  bank_indonesia: "Bank Indonesia",
  dividend: "dividend",
  earnings: "earnings",
};

const day = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
  timeZone: "UTC",
});
const localDay = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});

/** A calendar date, which must not move across time zones. */
export function formatDay(date: string): string {
  return day.format(new Date(`${date}T00:00:00Z`));
}

/** The viewer's own time when the time is known, otherwise the date. */
export function formatWhen(event: MarketEvent): string {
  return event.at ? localDay.format(new Date(event.at)) : formatDay(event.date);
}

function localMidnight(time: Date): number {
  return Date.UTC(time.getFullYear(), time.getMonth(), time.getDate());
}

/** "Today", "Tomorrow", or "In 5 days", by the viewer's calendar. */
export function formatDistance(event: MarketEvent, now: Date): string {
  const then = event.at ? localMidnight(new Date(event.at)) : Date.parse(event.date);
  const days = Math.round((then - localMidnight(now)) / 86_400_000);
  if (days <= 0) return "Today";
  return days === 1 ? "Tomorrow" : `In ${days} days`;
}

export function dividendAmount(
  event: MarketEvent,
  instrument: Instrument,
): string | null {
  if (event.amount === null) return null;
  const decimals = event.amount.split(".")[1]?.length ?? 0;
  return formatPrice(
    event.amount,
    instrument.currency,
    Math.max(decimals, instrument.price_decimals),
  );
}

export function titleOf(event: MarketEvent, instrument?: Instrument): string {
  switch (event.kind) {
    case "fed":
      return "US Federal Reserve rate decision";
    case "bank_indonesia":
      return "Bank Indonesia rate decision";
    case "dividend":
      return `${instrument?.name ?? event.symbol} ex-dividend date`;
    case "earnings":
      return `${instrument?.name ?? event.symbol} earnings report`;
  }
}

/** Extra facts, in the order they matter. */
export function detailsOf(event: MarketEvent, instrument?: Instrument): string[] {
  const details: string[] = [];
  if (!event.confirmed) details.push("Estimated date, not announced yet");
  const amount = instrument && dividendAmount(event, instrument);
  if (amount) details.push(`${amount} a share`);
  if (event.last_day_to_buy) {
    details.push(
      `Last trading day that includes it: ${formatDay(event.last_day_to_buy)}`,
    );
  }
  if (instrument?.market === "nasdaq") details.push("Date in New York");
  return details;
}
