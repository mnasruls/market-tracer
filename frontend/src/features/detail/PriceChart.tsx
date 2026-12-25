import {
  CandlestickSeries,
  createChart,
  createSeriesMarkers,
  HistogramSeries,
  type IChartApi,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
  type MouseEventParams,
  type SeriesMarker,
  type Time,
  type UTCTimestamp,
} from "lightweight-charts";
import { useEffect, useRef, useState } from "react";
import type { Candle } from "../../api/types";
import { formatCompact, formatPrice } from "../../lib/format";
import type { Theme } from "../../lib/storage";
import { chartTime, formatCandleTime } from "./chartTime";

interface Props {
  candles: Candle[];
  /** Notes on single candles, by candle time. */
  marks: Map<number, string>;
  /** Candles that carry a news dot. */
  newsTimes: number[];
  selectedNews: number | null;
  onSelectNews: (time: number) => void;
  intervalSeconds: number;
  /** Changes when a different chart is shown, which resets the zoom. */
  viewKey: string;
  currency: string;
  decimals: number;
  theme: Theme;
  label: string;
}

interface Handles {
  chart: IChartApi;
  prices: ISeriesApi<"Candlestick">;
  volumes: ISeriesApi<"Histogram">;
  markers: ISeriesMarkersPluginApi<Time>;
}

function colors() {
  const style = getComputedStyle(document.documentElement);
  const read = (name: string) => style.getPropertyValue(name).trim();
  return {
    up: read("--up"),
    down: read("--down"),
    muted: read("--muted"),
    line: read("--line"),
    raised: read("--raised"),
    gold: read("--gold"),
    news: read("--series-1"),
    ink: read("--ink"),
  };
}

/** How far from a dot a tap may land, in pixels. */
const TAP_DISTANCE = 24;

function nearest(times: number[], distance: (time: number) => number): number | null {
  let best: number | null = null;
  let shortest = TAP_DISTANCE;
  for (const time of times) {
    const length = distance(time);
    if (length <= shortest) [best, shortest] = [time, length];
  }
  return best;
}

function dot(
  time: UTCTimestamp,
  position: "aboveBar" | "belowBar",
  color: string,
  size: number,
  text?: string,
): SeriesMarker<Time> {
  return { time, position, shape: "circle", color, size, text };
}

export default function PriceChart(props: Props) {
  const { candles, marks, intervalSeconds, viewKey, currency, decimals, theme, label } =
    props;
  const container = useRef<HTMLDivElement>(null);
  const handles = useRef<Handles | null>(null);
  const fitted = useRef("");
  const { newsTimes, selectedNews, onSelectNews } = props;
  const [hovered, setHovered] = useState<number | null>(null);

  useEffect(() => {
    if (!container.current) return;
    const chart = createChart(container.current, {
      autoSize: true,
      layout: {
        background: { color: "transparent" },
        fontFamily: "Martian Mono Variable",
      },
      rightPriceScale: {
        borderVisible: false,
        scaleMargins: { top: 0.08, bottom: 0.24 },
      },
      // Small enough that a month of hourly points fits on a phone.
      timeScale: { minBarSpacing: 0.05, secondsVisible: false },
      handleScroll: { vertTouchDrag: false },
    });
    const prices = chart.addSeries(CandlestickSeries, { borderVisible: false });
    const volumes = chart.addSeries(HistogramSeries, {
      priceScaleId: "",
      priceFormat: { type: "volume" },
      lastValueVisible: false,
      priceLineVisible: false,
    });
    volumes.priceScale().applyOptions({ scaleMargins: { top: 0.82, bottom: 0 } });
    chart.subscribeCrosshairMove(({ logical, point }) => {
      setHovered(point && logical !== undefined ? logical : null);
    });
    const markers = createSeriesMarkers(prices);
    handles.current = { chart, prices, volumes, markers };
    return () => {
      handles.current = null;
      fitted.current = "";
      chart.remove();
    };
  }, []);

  useEffect(() => {
    if (!handles.current) return;
    const { chart, prices, volumes } = handles.current;
    const { up, down, muted, line, raised } = colors();
    chart.applyOptions({
      layout: { textColor: muted, fontSize: 11 },
      grid: { vertLines: { visible: false }, horzLines: { color: line } },
      crosshair: {
        vertLine: { color: muted, labelBackgroundColor: raised },
        horzLine: { color: muted, labelBackgroundColor: raised },
      },
      timeScale: { borderColor: line, timeVisible: intervalSeconds < 86_400 },
      localization: {
        priceFormatter: (price: number) => formatPrice(String(price), currency, decimals),
      },
    });
    prices.applyOptions({
      upColor: up,
      downColor: down,
      wickUpColor: up,
      wickDownColor: down,
      priceFormat: { type: "price", precision: decimals, minMove: 10 ** -decimals },
    });
    const rows = candles.map((candle) => ({
      time: chartTime(candle.time, intervalSeconds) as UTCTimestamp,
      open: Number(candle.open),
      high: Number(candle.high),
      low: Number(candle.low),
      close: Number(candle.close),
    }));
    prices.setData(rows);
    volumes.setData(
      rows.map(({ time, open, close }, index) => ({
        time,
        value: Number(candles[index]?.volume ?? 0),
        color: `${close >= open ? up : down}66`,
      })),
    );
    if (fitted.current !== viewKey && rows.length > 0) {
      chart.timeScale().fitContent();
      fitted.current = viewKey;
    }
  }, [candles, intervalSeconds, viewKey, currency, decimals, theme]);

  useEffect(() => {
    if (!handles.current) return;
    const { gold, news, ink } = colors();
    const place = (time: number) => chartTime(time, intervalSeconds) as UTCTimestamp;
    const dots = new Set(newsTimes);
    handles.current.markers.setMarkers(
      candles.flatMap(({ time }): SeriesMarker<Time>[] => [
        ...(marks.has(time) ? [dot(place(time), "belowBar", gold, 1, "D")] : []),
        ...(dots.has(time)
          ? [
              time === selectedNews
                ? dot(place(time), "aboveBar", ink, 1.6)
                : dot(place(time), "aboveBar", news, 0.8),
            ]
          : []),
      ]),
    );
  }, [candles, marks, newsTimes, selectedNews, intervalSeconds, theme]);

  useEffect(() => {
    const chart = handles.current?.chart;
    if (!chart) return;
    const select = ({ point }: MouseEventParams) => {
      if (!point) return;
      const near = nearest(newsTimes, (time) => {
        const x = chart
          .timeScale()
          .timeToCoordinate(chartTime(time, intervalSeconds) as UTCTimestamp);
        return x === null ? Infinity : Math.abs(x - point.x);
      });
      if (near !== null) onSelectNews(near);
    };
    chart.subscribeClick(select);
    return () => chart.unsubscribeClick(select);
  }, [newsTimes, onSelectNews, intervalSeconds]);

  const shown = (hovered === null ? undefined : candles[hovered]) ?? candles.at(-1);
  const price = (value: string) => formatPrice(value, currency, decimals);
  return (
    <figure>
      <figcaption className="figures flex min-h-14 flex-wrap content-start sm:min-h-10 items-baseline gap-x-4 gap-y-1 text-xs">
        {shown && (
          <>
            <span className="text-muted">
              {formatCandleTime(shown.time, intervalSeconds)}
            </span>
            {(["open", "high", "low", "close"] as const).map((field) => (
              <span key={field}>
                {price(shown[field])}{" "}
                <span className="font-sans text-muted">{field}</span>
              </span>
            ))}
            <span>
              {formatCompact(shown.volume)}{" "}
              <span className="font-sans text-muted">volume</span>
            </span>
            {marks.has(shown.time) && (
              <span className="font-sans text-gold">{marks.get(shown.time)}</span>
            )}
          </>
        )}
      </figcaption>
      <div
        ref={container}
        role="img"
        aria-label={`${label}. The same data is in the table below.`}
        className="h-[340px] sm:h-[440px]"
      />
    </figure>
  );
}
