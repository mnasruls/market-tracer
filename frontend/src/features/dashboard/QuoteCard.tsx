import { Link } from "react-router";
import { useQuote } from "../../api/quotes";
import type { Instrument, Quote } from "../../api/types";
import { Change } from "../../components/Change";
import { Price } from "../../components/Price";
import { Sparkline } from "../../components/Sparkline";
import { StatusBadge } from "../../components/StatusBadge";
import {
  CHANGE_LABEL,
  direction,
  formatAsOf,
  formatPrice,
  SOURCE_LABEL,
} from "../../lib/format";

interface Props {
  instrument: Instrument;
  closes: string[];
  pinned: boolean;
  onTogglePin: () => void;
  now: Date;
}

export function QuoteCard({ instrument, closes, pinned, onTogglePin, now }: Props) {
  const quote = useQuote(instrument.symbol);
  const { symbol, name } = instrument;
  return (
    <li className="group relative flex flex-col rounded-xl border border-line bg-surface p-4 transition-colors hover:border-gold/60">
      <div className="flex items-start gap-2">
        <div className="mr-auto min-w-0">
          <h3 className="font-semibold">
            {/* The link covers the whole card. The pin button sits above it. */}
            <Link to={`/asset/${symbol}`} className="after:absolute after:inset-0">
              {symbol}
            </Link>
          </h3>
          <p className="truncate text-sm text-muted">{name}</p>
        </div>
        {quote && <StatusBadge status={quote.status} />}
        <button
          type="button"
          onClick={onTogglePin}
          aria-pressed={pinned}
          aria-label={`Pin ${name}`}
          className={`relative z-10 -mt-1.5 -mr-2 grid size-8 place-items-center rounded-md hover:bg-raised ${pinned ? "text-gold" : "text-muted"}`}
        >
          <svg viewBox="0 0 20 20" className="size-4" aria-hidden="true">
            <path
              d="M10 2.2l2.4 4.9 5.4.8-3.9 3.8.9 5.4-4.8-2.6-4.8 2.6.9-5.4L2.2 7.9l5.4-.8z"
              fill={pinned ? "currentColor" : "none"}
              stroke="currentColor"
              strokeWidth="1.5"
              strokeLinejoin="round"
            />
          </svg>
        </button>
      </div>
      {quote ? (
        <Body quote={quote} instrument={instrument} closes={closes} now={now} />
      ) : (
        <Empty />
      )}
    </li>
  );
}

function Body({
  quote,
  instrument,
  closes,
  now,
}: {
  quote: Quote;
  instrument: Instrument;
  closes: string[];
  now: Date;
}) {
  const { currency, price_decimals: decimals, unit } = instrument;
  return (
    <>
      <p className="mt-4 text-[1.6rem] leading-tight font-semibold">
        <Price value={quote.price} currency={currency} decimals={decimals} />
        <span className="ml-1.5 font-sans text-xs font-normal text-muted">
          {currency === "USDT" ? "USDT" : unit === "oz" ? "per oz" : ""}
        </span>
      </p>
      {quote.converted && (
        <p className="mt-0.5 text-sm">
          <span className="figures">
            {formatPrice(quote.converted.price, quote.converted.currency, 0)}
          </span>{" "}
          <span className="text-muted">
            per {quote.converted.unit}, before dealer margin
          </span>
        </p>
      )}
      <p className="mt-1 text-[0.8rem]">
        <Change quote={quote} decimals={decimals} />
      </p>
      <p className="text-xs text-muted">{CHANGE_LABEL[quote.change_basis]}</p>
      <div className="mt-auto pt-3">
        <Sparkline values={closes} trend={direction(quote.change_pct)} />
      </div>
      <p className="mt-2 flex justify-between gap-2 text-xs text-muted">
        <span>
          {SOURCE_LABEL[quote.source]}
          {quote.price_basis === "perpetual" && ", perpetual"}
        </span>
        <time dateTime={quote.as_of}>{formatAsOf(quote.as_of, now)}</time>
      </p>
    </>
  );
}

function Empty() {
  return (
    <p className="grid min-h-36 place-items-center text-sm text-muted">
      Waiting for a price
    </p>
  );
}
