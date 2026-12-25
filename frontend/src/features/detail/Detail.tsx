import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { lazy, Suspense, useState } from "react";
import { Link, useParams } from "react-router";
import { featuresQuery } from "../../api/alerts";
import { eventsQuery } from "../../api/events";
import { assetNewsQuery, candlesQuery, instrumentsQuery } from "../../api/client";
import { useQuote } from "../../api/quotes";
import { RANGES, type Instrument, type Quote, type Range } from "../../api/types";
import { Change } from "../../components/Change";
import { NewsList } from "../../components/NewsList";
import { LoadError } from "../../components/LoadError";
import { Price } from "../../components/Price";
import { RANGE_NAME, RangePicker } from "../../components/RangePicker";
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
import { ChartNews } from "./ChartNews";
import { groupNews } from "./newsMarks";
import { dividendsByCandle } from "./dividendMarks";
import { OutlookPanel } from "./OutlookPanel";

// The chart library is large, so the rest of the page does not wait for it.
const PriceChart = lazy(() => import("./PriceChart"));

export function Detail({ theme }: { theme: Theme }) {
  const { symbol = "" } = useParams();
  const instruments = useQuery(instrumentsQuery);
  if (instruments.isPending) return <div className="min-h-screen" role="status" />;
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
  const interval = series?.interval_seconds ?? 300;
  const candles = series ? withLiveCandle(series, quote) : [];
  const dividends = dividendsByCandle(
    candles,
    interval,
    calendar.data?.past_dividends ?? [],
  );
  const [newsShown, setNewsShown] = useState(true);
  const [selected, setSelected] = useState<number | null>(null);
  const changeRange = (next: Range) => {
    setRange(next);
    setSelected(null);
  };
  const stories = useQuery(assetNewsQuery(symbol));
  const news = groupNews(candles, interval, stories.data ?? []);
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
          {quote ? (
            <Headline quote={quote} instrument={instrument} />
          ) : (
            <div className="h-[76px] sm:h-[84px]" />
          )}
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <Link
            to={`/compare?assets=${symbol}`}
            className="text-sm font-medium text-gold underline"
          >
            Compare
          </Link>
          <RangePicker ranges={RANGES} value={range} onChange={changeRange} />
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
            <Suspense fallback={<div className="h-[396px] sm:h-[480px]" />}>
              {" "}
              <PriceChart
                candles={candles}
                marks={dividendLabels}
                newsTimes={newsShown ? news.map((group) => group.time) : []}
                selectedNews={selected}
                onSelectNews={setSelected}
                intervalSeconds={interval}
                viewKey={series ? `${symbol}:${series.range}` : ""}
                currency={currency}
                decimals={decimals}
                theme={theme}
                label={`${name} price chart, ${RANGE_NAME[range]}`}
              />
            </Suspense>
          </div>
        )}
        {(!series || candles.length > 0) && (
          <ChartNews
            loading={!series || stories.isPending}
            groups={news}
            intervalSeconds={interval}
            shown={newsShown}
            onToggle={() => setNewsShown(!newsShown)}
            selected={selected}
            onSelect={setSelected}
          />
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
      {!series && <div className="mt-4 h-[46px]" />}
      {series && candles.length > 0 && (
        <CandleTable
          candles={candles}
          marks={dividendLabels}
          intervalSeconds={series.interval_seconds}
          currency={currency}
          decimals={decimals}
        />
      )}
      {quote ? (
        <Facts quote={quote} instrument={instrument} />
      ) : (
        <div className="mt-6 h-[188px] sm:h-[116px] lg:h-12" />
      )}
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
