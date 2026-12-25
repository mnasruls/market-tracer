import { keepPreviousData, useQueries, useQuery } from "@tanstack/react-query";
import { lazy, Suspense, useMemo, useState } from "react";
import { useSearchParams } from "react-router";
import { candlesQuery, instrumentsQuery } from "../../api/client";
import { RANGES, type Instrument, type Range } from "../../api/types";
import { LoadError } from "../../components/LoadError";
import { RangePicker, RANGE_NAME } from "../../components/RangePicker";
import { formatPercent } from "../../lib/format";
import type { Theme } from "../../lib/storage";
import { formatCandleTime } from "../detail/chartTime";
import { unitPrice } from "../portfolio/amounts";
import { compareSeries, type CompareRow } from "./compareSeries";
import { CompareTable } from "./CompareTable";
import { MAX_ASSETS, parseSlots, toggleSlot } from "./slots";

const CompareChart = lazy(() => import("./CompareChart"));

/** Exchanges are open at different hours, so one day compares nothing. */
const COMPARE_RANGES = RANGES.filter((range) => range !== "1d");

export interface Line {
  symbol: string;
  slot: number;
  instrument: Instrument;
}

export function ComparePage({ theme }: { theme: Theme }) {
  const instruments = useQuery(instrumentsQuery);
  if (instruments.isPending) return <div className="min-h-screen" role="status" />;
  if (instruments.isError) {
    return <LoadError what="the assets" onRetry={() => void instruments.refetch()} />;
  }
  return <Compare instruments={instruments.data} theme={theme} />;
}

function Compare({ instruments, theme }: { instruments: Instrument[]; theme: Theme }) {
  const [params, setParams] = useSearchParams();
  const slots = parseSlots(
    params.get("assets"),
    instruments.map((item) => item.symbol),
  );
  const range = COMPARE_RANGES.find((item) => item === params.get("range")) ?? "1y";
  const update = (nextSlots: string[], nextRange: Range) =>
    setParams(
      { assets: nextSlots.join(","), range: nextRange },
      { replace: true, preventScrollReset: true },
    );
  const full = slots.filter(Boolean).length >= MAX_ASSETS;

  return (
    <>
      <title>Compare | Market Tracer</title>
      <h1 className="mt-2 text-2xl font-semibold">Compare assets</h1>
      <div className="mt-4 flex flex-wrap items-center justify-between gap-4">
        <div
          role="group"
          aria-label="Assets, up to four"
          className="flex flex-wrap gap-2"
        >
          {instruments.map(({ symbol, name }) => {
            const slot = slots.indexOf(symbol);
            return (
              <button
                key={symbol}
                type="button"
                title={name}
                aria-pressed={slot >= 0}
                disabled={slot < 0 && full}
                onClick={() => update(toggleSlot(slots, symbol), range)}
                className={`flex min-h-9 items-center gap-2 rounded-lg border px-3 text-sm font-medium disabled:cursor-not-allowed disabled:opacity-40 ${slot >= 0 ? "border-ink bg-raised" : "border-line text-muted hover:text-ink"}`}
              >
                {slot >= 0 && <LineKey slot={slot} />}
                {symbol}
              </button>
            );
          })}
        </div>
        <RangePicker
          ranges={COMPARE_RANGES}
          value={range}
          onChange={(next) => update(slots, next)}
        />
      </div>
      <Result
        lines={slots.flatMap((symbol, slot) => {
          const instrument = instruments.find((item) => item.symbol === symbol);
          return instrument ? [{ symbol, slot, instrument }] : [];
        })}
        range={range}
        theme={theme}
      />
    </>
  );
}

/** A short stroke in the line's color. */
function LineKey({ slot }: { slot: number }) {
  return (
    <span
      aria-hidden="true"
      className="h-0.5 w-4 rounded-full"
      style={{ background: `var(--series-${slot + 1})` }}
    />
  );
}

function Result({ lines, range, theme }: { lines: Line[]; range: Range; theme: Theme }) {
  const [hovered, setHovered] = useState<number | null>(null);
  const queries = useQueries({
    queries: lines.map(({ symbol }) => ({
      ...candlesQuery(symbol, range),
      placeholderData: keepPreviousData,
    })),
    combine: (results) => ({
      series: results.map((result) => result.data),
      failed: results.some((result) => result.isError && !result.data),
      loading: results.some((result) => result.isPlaceholderData || result.isPending),
      retry: () => results.forEach((result) => void result.refetch()),
    }),
  });
  const { series, failed, loading } = queries;
  // Every range uses one candle width, so any loaded series can supply it.
  const interval = series.find(Boolean)?.interval_seconds ?? 86_400;
  const ready = series.every(
    (item, index) => item?.symbol === lines[index]?.symbol && item?.range === range,
  );
  const { rows, limitedBy } = useMemo(
    () =>
      compareSeries(
        ready
          ? series.flatMap((item) =>
              item ? [{ symbol: item.symbol, candles: item.candles }] : [],
            )
          : [],
      ),
    [series, ready],
  );

  if (lines.length === 0) {
    return <Empty text="Choose up to four assets to compare." />;
  }
  if (failed) {
    return (
      <div className="mt-6">
        <LoadError what="the comparison" onRetry={queries.retry} />
      </div>
    );
  }
  if (rows.length === 0) {
    return loading || !ready ? (
      <div
        role="status"
        aria-label="Loading comparison"
        className="mt-6 h-[420px] rounded-xl bg-surface sm:h-[540px]"
      />
    ) : (
      <Empty text="One of these assets has no price history yet." />
    );
  }
  const first = rows[0] as CompareRow;
  const shown = (hovered === null ? undefined : rows[hovered]) ?? rows.at(-1) ?? first;
  const gold = lines.some(({ instrument }) => instrument.history_basis === "futures");
  return (
    <>
      <figure className="mt-6 rounded-xl border border-line bg-surface p-4">
        <figcaption>
          <p className="text-sm text-muted">
            {formatCandleTime(first.time, interval)} to{" "}
            {formatCandleTime(shown.time, interval)}
          </p>
          <ul className="mt-2 mb-3 grid grid-cols-2 gap-x-6 gap-y-2 lg:grid-cols-4">
            {lines.map(({ symbol, slot, instrument }, index) => {
              const value = shown.values[index];
              return (
                <li key={symbol}>
                  <span className="figures text-lg font-semibold">
                    {formatPercent(value?.pct ?? 0)}
                  </span>
                  <span className="flex items-center gap-2 text-sm">
                    <LineKey slot={slot} /> {symbol}
                  </span>
                  <span className="figures text-xs text-muted">
                    {value && unitPrice(value.close, instrument.currency)}
                  </span>
                </li>
              );
            })}
          </ul>
        </figcaption>
        <Suspense fallback={<div className="h-[340px] sm:h-[460px]" />}>
          <CompareChart
            rows={rows}
            lines={lines}
            intervalSeconds={interval}
            viewKey={`${range}:${lines.map(({ symbol }) => symbol).join()}`}
            theme={theme}
            label={`Percentage change of ${lines.map(({ symbol }) => symbol).join(", ")} over ${RANGE_NAME[range]}`}
            onHover={setHovered}
          />
        </Suspense>
      </figure>
      <CompareTable rows={rows} lines={lines} intervalSeconds={interval} />
      <ul className="mt-4 max-w-prose list-disc space-y-1 pl-5 text-sm text-muted">
        {limitedBy && (
          <li>
            Starts on {formatCandleTime(first.time, interval)}, because {limitedBy} has no
            earlier prices here.
          </li>
        )}
        <li>
          Each asset is measured in its own currency, so changes in the exchange rate are
          not included. Dividends are not included either.
        </li>
        <li>While a market is closed, its line stays at the last known price.</li>
        {gold && <li>Gold uses COMEX futures prices.</li>}
      </ul>
    </>
  );
}

function Empty({ text }: { text: string }) {
  return (
    <p className="mt-6 rounded-xl border border-line bg-surface p-12 text-center text-muted">
      {text}
    </p>
  );
}
