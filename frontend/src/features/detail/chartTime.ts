const DAY = 86_400;

/**
 * The chart library draws every timestamp as UTC. Intraday times are shifted
 * so they read as local time. Daily candles carry a calendar date, which must
 * not move across time zones.
 */
export function chartTime(unix: number, intervalSeconds: number): number {
  if (intervalSeconds >= DAY) return unix;
  return unix - new Date(unix * 1000).getTimezoneOffset() * 60;
}

const intraday = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});
const daily = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
  timeZone: "UTC",
});

export function formatCandleTime(unix: number, intervalSeconds: number): string {
  return (intervalSeconds >= DAY ? daily : intraday).format(unix * 1000);
}
