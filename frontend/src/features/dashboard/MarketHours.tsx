import type { Market } from "../../api/types";
import { formatUpcoming } from "../../lib/format";

const DAY_MS = 24 * 60 * 60 * 1000;
const ROW =
  "grid grid-cols-[1fr_auto] items-center gap-x-4 gap-y-1.5 sm:grid-cols-[12rem_1fr_9rem]";
const HOURS = [0, 6, 12, 18, 24];

interface Bar {
  left: number;
  width: number;
}

/** Sessions as percentages of the viewer's local day. Exported for tests. */
export function dayBars(sessions: Market["sessions"], dayStart: number): Bar[] {
  return sessions.flatMap(({ open, close }) => {
    const from = Math.max(Date.parse(open) - dayStart, 0);
    const to = Math.min(Date.parse(close) - dayStart, DAY_MS);
    if (to <= from) return [];
    return [{ left: (from / DAY_MS) * 100, width: ((to - from) / DAY_MS) * 100 }];
  });
}

function describe(market: Market, now: Date): string {
  if (!market.next_change) return "Always open";
  const at = formatUpcoming(market.next_change, now);
  return market.is_open ? `Open until ${at}` : `Opens ${at}`;
}

/** Which markets trade when, across the viewer's day. */
export function MarketHours({ markets, now }: { markets: Market[]; now: Date }) {
  const dayStart = new Date(now).setHours(0, 0, 0, 0);
  const progress = ((now.getTime() - dayStart) / DAY_MS) * 100;
  return (
    <section
      aria-label="Market hours today"
      className="rounded-xl border border-line bg-surface p-4 sm:p-5"
    >
      <div className="grid gap-2.5">
        {markets.map((market) => (
          <div key={market.market} className={ROW}>
            <h2 className={`text-sm ${market.is_open ? "font-semibold" : "text-muted"}`}>
              {market.name}
            </h2>
            <div className="relative order-last col-span-2 h-3.5 rounded-sm bg-raised sm:order-none sm:col-span-1">
              {dayBars(market.sessions, dayStart).map(({ left, width }) => (
                <span
                  key={left}
                  className={`absolute inset-y-0 rounded-sm ${market.is_open ? "bg-gold" : "bg-muted/45"}`}
                  style={{ left: `${left}%`, width: `${width}%` }}
                />
              ))}
              <span
                className="absolute -inset-y-1 w-0.5 bg-ink"
                style={{ left: `${progress}%` }}
              />
            </div>
            <p className="text-right text-sm text-muted">{describe(market, now)}</p>
          </div>
        ))}
        <div aria-hidden="true" className={ROW}>
          <div className="figures relative col-span-2 h-4 text-[0.65rem] text-muted sm:col-span-1 sm:col-start-2">
            {HOURS.map((hour) => (
              <span
                key={hour}
                className={`absolute ${hour === 0 ? "" : hour === 24 ? "-translate-x-full" : "-translate-x-1/2"}`}
                style={{ left: `${(hour / 24) * 100}%` }}
              >
                {String(hour).padStart(2, "0")}:00
              </span>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
