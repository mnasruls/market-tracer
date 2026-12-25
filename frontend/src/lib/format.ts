import type { ChangeBasis, Source, Status, Topic } from "../api/types";

const LOCALE = "en-US";
const SYMBOLS: Record<string, string> = { IDR: "Rp", USD: "$" };

/** Formats a decimal string without going through a float. */
function decimal(value: string, options: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(LOCALE, options).format(
    value as Intl.StringNumericLiteral,
  );
}

export function formatPrice(value: string, currency: string, decimals: number): string {
  const number = decimal(value, {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
  return `${SYMBOLS[currency] ?? ""}${number}`;
}

export function formatSigned(value: string, decimals: number): string {
  return decimal(value, {
    signDisplay: "exceptZero",
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

export function formatPercent(value: number): string {
  // Rounded first, so that a tiny loss does not read as -0.00%.
  const rounded = Number(value.toFixed(2)) || 0;
  return `${formatSigned(String(rounded), 2)}%`;
}

export function formatCompact(value: string): string {
  return decimal(value, { notation: "compact", maximumFractionDigits: 2 });
}

export type Direction = "up" | "down" | "flat";

export function direction(value: string | null): Direction {
  const number = Number(value ?? 0);
  if (number > 0) return "up";
  return number < 0 ? "down" : "flat";
}

const time = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });
const seconds = new Intl.DateTimeFormat("en-GB", {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
});
const dayAndTime = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  hour: "2-digit",
  minute: "2-digit",
});
const dateAndTime = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});

/** Local time, with the date added when it is not today. */
export function formatAsOf(iso: string, now: Date, withSeconds = false): string {
  const date = new Date(iso);
  if (date.toDateString() !== now.toDateString()) return dateAndTime.format(date);
  return (withSeconds ? seconds : time).format(date);
}

/** Local time, with the weekday added when it is not today. */
export function formatUpcoming(iso: string, now: Date): string {
  const date = new Date(iso);
  const sameDay = date.toDateString() === now.toDateString();
  return (sameDay ? time : dayAndTime).format(date);
}

/** How long ago something was published, in whole units. */
export function formatAge(iso: string, now: Date): string {
  const minutes = Math.max(0, Math.floor((now.getTime() - Date.parse(iso)) / 60_000));
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? "1 day ago" : `${days} days ago`;
}

export const TOPIC_LABEL: Record<Topic, string> = {
  quantum: "Quantum computing",
  security: "Security",
  regulation: "Regulation",
  rates: "Rates and inflation",
  earnings: "Earnings",
  flows: "Money flows",
  geopolitics: "Geopolitics",
  technology: "Technology",
};

export const STATUS_LABEL: Record<Status, string> = {
  live: "Live",
  delayed: "Delayed",
  closed: "Closed",
  stale: "Stale",
};

export const SOURCE_LABEL: Record<Source, string> = {
  binance: "Binance",
  hyperliquid: "Hyperliquid",
  yahoo: "Yahoo Finance",
  gold_api: "gold-api.com",
};

export const CHANGE_LABEL: Record<ChangeBasis, string> = {
  previous_close: "vs previous close",
  rolling24h: "past 24 hours",
  futures_previous_close: "COMEX futures vs previous close",
};
