import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, useParams } from "react-router";
import { featuresQuery } from "../../api/alerts";
import { eventsQuery } from "../../api/events";
import { candlesQuery, instrumentsQuery } from "../../api/client";
import { useQuote } from "../../api/quotes";
import { RANGES, type Instrument, type Quote, type Range } from "../../api/types";
import { Change } from "../../components/Change";
import { NewsList } from "../../components/NewsList";
import { LoadError } from "../../components/LoadError";
import { Price } from "../../components/Price";
import { StatusBadge } from "../../components/StatusBadge";
import {
  CHANGE_LABEL,
  formatAsOf,
  formatCompact,
  formatPrice,
  SOURCE_LABEL,
} from "../../lib/format";
import { withLiveCandle } from "../../lib/liveCandle";
import type { Theme } from "../../lib/storage";
import { useNow } from "../../lib/useNow";
import { ComingUp } from "../events/ComingUp";
import { formatDay, dividendAmount } from "../events/eventText";
import { AlertForm } from "../alerts/AlertForm";
import { CandleTable } from "./CandleTable";
import { dividendsByCandle } from "./dividendMarks";
import { OutlookPanel } from "./OutlookPanel";
import { PriceChart } from "./PriceChart";

const RANGE_NAME: Record<Range, string> = {
  "1d": "1 day",
  "1w": "1 week",
  "1m": "1 month",
  "1y": "1 year",
  "5y": "5 years",
};

export default function Detail({ theme }: { theme: Theme }) {
  const { symbol = "" } = useParams();
  const instruments = useQuery(instrumentsQuery);
  if (instruments.isPending) return <div className="min-h-[70vh]" role="status" />;
  if (instruments.isError) {
    return <LoadError what="this asset" onRetry={() => void instruments.refetch()} />;
  }
  const instrument = instruments.data.find((item) => item.symbol === symbol);
  return (
    <>
      <Link to="/" className="inline-block py-2 text-sm text-muted hover:text-ink">
        ← All prices
      </Link>
      {instrument ? (
        <Asset key={symbol} instrument={instrument} theme={theme} />
      ) : (
        <h1 className="py-16 text-center text-2xl font-semibold">
          {symbol} is not tracked here
        </h1>
      )}
    </>
  );
}

function Asset({ instrument, theme }: { instrument: Instrument; theme: Theme }) {
  const { symbol, name, currency, price_decimals: decimals } = instrument;
  const [range, setRange] = useState<Range>("1d");
  const quote = useQuote(symbol);
  const features = useQuery(featuresQuery);
  const query = useQuery({
    ...candlesQuery(symbol, range),
    placeholderData: keepPreviousData,
  });
  const series = query.data;
  const calendar = useQuery(eventsQuery(symbol));
  const candles = series ? withLiveCandle(series, quote) : [];
  const dividends = dividendsByCandle(
    candles,
    series?.interval_seconds ?? 300,
    calendar.data?.past_dividends ?? [],
  );
  const dividendLabels = new Map(
    [...dividends].map(([time, dividend]) => [
      time,
      `Dividend ${dividendAmount(dividend, instrument)}, ex-date ${formatDay(dividend.date)}`,
    ]),
  );

  return (
    <article>
      <title>{`${symbol} | Market Tracer`}</title>
      <div className="mt-2 flex flex-wrap items-end justify-between gap-x-8 gap-y-4">
        <div>
          <h1 className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xl font-semibold">
            {name} <span className="font-normal text-muted">{symbol}</span>
            {quote && <StatusBadge status={quote.status} />}
          </h1>
          {quote && <Headline quote={quote} instrument={instrument} />}
        </div>
        <div
          role="group"
          aria-label="Chart range"
          className="flex rounded-lg border border-line p-1"
        >
          {RANGES.map((option) => (
            <button
              key={option}
              type="button"
              aria-pressed={option === range}
              title={RANGE_NAME[option]}
              onClick={() => setRange(option)}
              className={`min-h-9 rounded-md px-3.5 text-sm font-medium uppercase ${option === range ? "bg-gold text-bg" : "text-muted hover:text-ink"}`}
            >
              {option}
            </button>
          ))}
        </div>
      </div>

      <div className="mt-6 rounded-xl border border-line bg-surface p-4">
        {query.isError && !series ? (
          <LoadError what="the chart" onRetry={() => void query.refetch()} />
        ) : series && candles.length === 0 ? (
          <p className="grid h-80 place-items-center text-muted">No price history yet</p>
        ) : (
          <div
            className={`transition-opacity ${query.isPlaceholderData ? "opacity-50" : ""}`}
          >
            <PriceChart
              candles={candles}
              marks={dividendLabels}
              intervalSeconds={series?.interval_seconds ?? 300}
              viewKey={series ? `${symbol}:${series.range}` : ""}
              currency={currency}
              decimals={decimals}
              theme={theme}
              label={`${name} price chart, ${RANGE_NAME[range]}`}
            />
          </div>
        )}
        {dividendLabels.size > 0 && (
          <p className="mt-3 text-sm text-muted">
            D marks an ex-dividend date. Shares usually open lower by about the dividend
            that day, because new buyers no longer receive it.
          </p>
        )}
        {series?.price_basis === "futures" && (
          <p className="mt-3 text-sm text-muted">
            This chart shows COMEX gold futures, which trade at a slightly different price
            from the spot price above.
          </p>
        )}
      </div>
      {series && candles.length > 0 && (
        <CandleTable
          candles={candles}
          marks={dividendLabels}
          intervalSeconds={series.interval_seconds}
          currency={currency}
          decimals={decimals}
        />
      )}
      {quote && <Facts quote={quote} instrument={instrument} />}
      <ComingUp
        instruments={[instrument]}
        asset={instrument}
        canAdd={features.data?.personal ?? false}
      />
      <OutlookPanel instrument={instrument} />
      {features.data?.personal && (
        <section aria-labelledby="alert-heading" className="mt-10">
          <h2 id="alert-heading" className="mb-3 text-lg font-semibold">
            Alert me
          </h2>
          <AlertForm instrument={instrument} />
        </section>
      )}
      <section aria-labelledby="news-heading" className="mt-10">
        <h2 id="news-heading" className="mb-3 text-lg font-semibold">
          News that can move {name}
        </h2>
        <NewsList filter={{ symbol }} />
      </section>
    </article>
  );
}

function Headline({ quote, instrument }: { quote: Quote; instrument: Instrument }) {
  const { currency, price_decimals: decimals, unit } = instrument;
  return (
    <>
      <p className="mt-2 text-4xl font-semibold sm:text-5xl">
        <Price value={quote.price} currency={currency} decimals={decimals} />
        <span className="ml-2 font-sans text-base font-normal text-muted">
          {currency === "USDT" ? "USDT" : unit === "oz" ? "per oz" : ""}
        </span>
      </p>
      <p className="mt-2 text-sm">
        <Change quote={quote} decimals={decimals} />{" "}
        <span className="text-muted">{CHANGE_LABEL[quote.change_basis]}</span>
      </p>
    </>
  );
}

function Facts({ quote, instrument }: { quote: Quote; instrument: Instrument }) {
  const now = useNow();
  const { currency, price_decimals: decimals, unit } = instrument;
  const span = instrument.market === "crypto" ? "24h" : "Day";
  const facts: [string, string][] = [];
  if (quote.converted) {
    const { price, currency: other, unit: per, rate } = quote.converted;
    facts.push([`Price per ${per}`, formatPrice(price, other, 0)]);
    facts.push(["USD to IDR", formatPrice(rate, "IDR", 0)]);
  }
  if (quote.day_high)
    facts.push([`${span} high`, formatPrice(quote.day_high, currency, decimals)]);
  if (quote.day_low)
    facts.push([`${span} low`, formatPrice(quote.day_low, currency, decimals)]);
  if (quote.volume) {
    const traded = unit === "share" ? "shares" : instrument.symbol;
    facts.push([`${span} volume`, `${formatCompact(quote.volume)} ${traded}`]);
  }
  const basis = quote.price_basis === "perpetual" ? " (perpetual futures)" : "";
  facts.push(["Source", SOURCE_LABEL[quote.source] + basis]);
  facts.push(["Price time", formatAsOf(quote.as_of, now, true)]);
  return (
    <dl className="mt-6 grid grid-cols-2 gap-x-6 gap-y-5 sm:grid-cols-3 lg:grid-cols-6">
      {facts.map(([label, value]) => (
        <div key={label}>
          <dt className="text-sm text-muted">{label}</dt>
          <dd className="mt-0.5 font-medium">{value}</dd>
        </div>
      ))}
    </dl>
  );
}
