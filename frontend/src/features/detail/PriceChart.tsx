import {
  CandlestickSeries,
  createChart,
  createSeriesMarkers,
  HistogramSeries,
  type IChartApi,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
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
  };
}

export function PriceChart(props: Props) {
  const { candles, marks, intervalSeconds, viewKey, currency, decimals, theme, label } =
    props;
  const container = useRef<HTMLDivElement>(null);
  const handles = useRef<Handles | null>(null);
  const fitted = useRef("");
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
    const { chart, prices, volumes, markers } = handles.current;
    const { up, down, muted, line, raised, gold } = colors();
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
    markers.setMarkers(
      candles
        .filter((candle) => marks.has(candle.time))
        .map((candle) => ({
          time: chartTime(candle.time, intervalSeconds) as UTCTimestamp,
          position: "belowBar",
          shape: "circle",
          color: gold,
          text: "D",
        })),
    );
    if (fitted.current !== viewKey && rows.length > 0) {
      chart.timeScale().fitContent();
      fitted.current = viewKey;
    }
  }, [candles, marks, intervalSeconds, viewKey, currency, decimals, theme]);

  const shown = (hovered === null ? undefined : candles[hovered]) ?? candles.at(-1);
  const price = (value: string) => formatPrice(value, currency, decimals);
  return (
    <figure>
      <figcaption className="figures flex min-h-10 flex-wrap items-baseline gap-x-4 gap-y-1 text-xs">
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
