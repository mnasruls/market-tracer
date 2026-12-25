import { Link } from "react-router";
import type {
  Summary,
  SummaryAsset,
  SummarySource,
  SummaryText,
} from "../../api/summary";
import type { Instrument } from "../../api/types";
import { TrendIcon } from "../../components/TrendIcon";
import {
  direction,
  formatAsOf,
  formatPrice,
  formatSigned,
  type Direction,
} from "../../lib/format";
import { formatDay } from "../events/eventText";

const COLOR: Record<Direction, string> = {
  up: "text-up",
  down: "text-down",
  flat: "text-muted",
};

/** Sentences come from a language model. Numbers and links come from us. */
export function MorningBrief(props: {
  summary: Summary;
  instruments: Instrument[];
  now: Date;
}) {
  const { summary, instruments, now } = props;
  const explained = summary.assets.filter((asset) => asset.note);
  const others = summary.assets.filter((asset) => !asset.note);
  return (
    <section aria-labelledby="brief-heading" className="mt-9">
      <div className="mb-3 flex flex-wrap items-baseline gap-x-3">
        <h2 id="brief-heading" className="text-lg font-semibold">
          Morning brief
        </h2>
        <p className="text-sm text-muted">
          {formatDay(summary.day)}, written by AI at{" "}
          <time dateTime={summary.created_at}>{formatAsOf(summary.created_at, now)}</time>
        </p>
      </div>
      <div className="rounded-xl border border-line bg-surface p-4 sm:p-5">
        {summary.overview && <Sourced content={summary.overview} large />}
        {explained.length > 0 && (
          <ul className="mt-5 grid gap-x-8 gap-y-5 lg:grid-cols-2">
            {explained.map((asset) => (
              <li key={asset.symbol}>
                <Change
                  asset={asset}
                  instrument={instruments.find((item) => item.symbol === asset.symbol)}
                />
                {asset.note && <Sourced content={asset.note} />}
              </li>
            ))}
          </ul>
        )}
        {others.length > 0 && (
          <>
            <h3 className="mt-5 text-sm text-muted">No headline to explain the move</h3>
            <ul className="mt-1.5 flex flex-wrap gap-x-6 gap-y-1.5">
              {others.map((asset) => (
                <li key={asset.symbol}>
                  <Change asset={asset} />
                </li>
              ))}
            </ul>
          </>
        )}
        {summary.coming_up && (
          <>
            <h3 className="mt-5 font-semibold">In the coming week</h3>
            <Sourced content={summary.coming_up} />
          </>
        )}
        <p
          role="note"
          className="mt-5 rounded-lg border border-gold/50 bg-gold/10 px-3.5 py-2.5 text-sm"
        >
          This is analysis only, not financial advice. AI can misread a headline, so check
          the sources. A headline may not be the reason for a move.
        </p>
      </div>
    </section>
  );
}

function Change({ asset, instrument }: { asset: SummaryAsset; instrument?: Instrument }) {
  const trend = direction(asset.change_pct);
  return (
    <p className="flex flex-wrap items-baseline gap-x-2">
      <Link
        to={`/asset/${asset.symbol}`}
        className="font-semibold hover:text-gold"
        title={asset.name}
      >
        {asset.symbol}
      </Link>
      <span className={`flex items-baseline gap-1 font-mono text-sm ${COLOR[trend]}`}>
        <TrendIcon trend={trend} />
        {formatSigned(asset.change_pct, 2)}%
      </span>
      <span className="text-xs text-muted">
        {instrument &&
          `to ${formatPrice(asset.close, instrument.currency, instrument.price_decimals)} `}
        on {formatDay(asset.date)}
        {asset.price_basis === "futures" && ", COMEX futures"}
      </span>
    </p>
  );
}

function Sourced({ content, large }: { content: SummaryText; large?: boolean }) {
  return (
    <div className="mt-1.5 first:mt-0">
      <p className={large ? "text-lg" : ""}>{content.text}</p>
      <ul className="mt-1.5 space-y-1 text-sm text-muted">
        {content.sources.map((source) => (
          <SourceItem key={source.url ?? source.title} source={source} />
        ))}
      </ul>
    </div>
  );
}

function SourceItem({ source }: { source: SummarySource }) {
  return (
    <li>
      {source.url ? (
        <a
          href={source.url}
          target="_blank"
          rel="noopener noreferrer"
          className="underline decoration-line underline-offset-2 hover:text-gold"
        >
          {source.title}
          <span className="sr-only"> (opens in a new tab)</span>
        </a>
      ) : (
        source.title
      )}{" "}
      <span className="text-xs">({source.publisher})</span>
    </li>
  );
}
