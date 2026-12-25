import { useQuery } from "@tanstack/react-query";
import { outlookQuery } from "../../api/client";
import type { Instrument, Lean, Outlook } from "../../api/types";
import { LoadError } from "../../components/LoadError";
import { TrendIcon } from "../../components/TrendIcon";
import { formatPrice, type Direction } from "../../lib/format";
import { describeTrackRecord, summarize } from "./outlookText";
import { RangeBar } from "./RangeBar";

const TREND: Record<Lean, Direction> = { up: "up", down: "down", mixed: "flat" };
const COLOR: Record<Lean, string> = {
  up: "text-up",
  down: "text-down",
  mixed: "text-muted",
};
const VOTE: Record<Lean, string> = {
  up: "Points up",
  down: "Points down",
  mixed: "Neutral",
};

export function OutlookPanel({ instrument }: { instrument: Instrument }) {
  const query = useQuery(outlookQuery(instrument.symbol));
  return (
    <section aria-labelledby="outlook-heading" className="mt-10">
      <h2 id="outlook-heading" className="mb-3 text-lg font-semibold">
        Technical outlook
      </h2>
      {query.isPending ? (
        <div role="status" className="h-80 rounded-xl bg-surface" />
      ) : query.isError ? (
        <LoadError what="the outlook" onRetry={() => void query.refetch()} />
      ) : query.data.outlook ? (
        <Content
          outlook={query.data.outlook}
          instrument={instrument}
          futures={query.data.price_basis === "futures"}
        />
      ) : (
        <p className="rounded-xl border border-line bg-surface p-8 text-center text-muted">
          Not enough price history for an outlook yet
        </p>
      )}
    </section>
  );
}

interface ContentProps {
  outlook: Outlook;
  instrument: Instrument;
  futures: boolean;
}

function Content({ outlook, instrument, futures }: ContentProps) {
  const { headline, detail } = summarize(outlook);
  const price = (value: string) =>
    formatPrice(value, instrument.currency, instrument.price_decimals);
  const days = instrument.market === "crypto" ? "days" : "trading days";
  return (
    <div className="grid rounded-xl border border-line bg-surface lg:grid-cols-2">
      <div className="p-4 sm:p-5">
        <p className="flex items-center gap-2.5 text-2xl font-semibold">
          <TrendIcon
            trend={TREND[outlook.lean]}
            className={`size-4 ${COLOR[outlook.lean]}`}
          />
          {headline}
        </p>
        <p className="mt-1 text-muted">{detail}</p>
        <p
          role="note"
          className="mt-4 rounded-lg border border-gold/50 bg-gold/10 px-3.5 py-2.5 text-sm"
        >
          This is analysis only, not financial advice.
        </p>

        <h3 className="mt-6 font-semibold">
          Typical range for the next {outlook.horizon_days} {days}
        </h3>
        <RangeBar outlook={outlook} price={price} />

        {outlook.track_record ? (
          <>
            <h3 className="mt-6 font-semibold">How this worked in the past</h3>
            {describeTrackRecord(outlook, days).map((sentence) => (
              <p key={sentence} className="mt-1.5 text-sm text-muted">
                {sentence}
              </p>
            ))}
          </>
        ) : (
          <p className="mt-6 text-sm text-muted">
            There is too little price history to check how these signals worked in the
            past.
          </p>
        )}
      </div>

      <div className="border-t border-line p-4 sm:p-5 lg:border-t-0 lg:border-l">
        <h3 className="font-semibold">Signals</h3>
        <ul>
          {outlook.signals.map(({ name, vote, reason }) => (
            <li
              key={name}
              className="flex gap-3 border-b border-line py-2.5 last:border-b-0"
            >
              <TrendIcon trend={TREND[vote]} className={`mt-1.5 ${COLOR[vote]}`} />
              <div className="min-w-0 grow">
                <p className="flex justify-between gap-3">
                  {name} <span className="shrink-0 text-sm text-muted">{VOTE[vote]}</span>
                </p>
                <p className="text-sm text-muted">{reason}</p>
              </div>
            </li>
          ))}
        </ul>
        <p className="mt-3 text-sm text-muted">
          Based on daily {futures ? "COMEX futures " : ""}prices up to{" "}
          {new Date(outlook.as_of).toLocaleDateString("en-GB", {
            day: "numeric",
            month: "short",
            year: "numeric",
            timeZone: "UTC",
          })}
          . News is not part of this calculation.
        </p>
      </div>
    </div>
  );
}
