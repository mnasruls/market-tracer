import {
  createChart,
  LineSeries,
  type IChartApi,
  type ISeriesApi,
  type UTCTimestamp,
} from "lightweight-charts";
import { useEffect, useRef } from "react";
import { formatPercent } from "../../lib/format";
import type { Theme } from "../../lib/storage";
import { chartTime } from "../detail/chartTime";
import type { CompareRow } from "./compareSeries";
import { MAX_ASSETS } from "./slots";

interface Props {
  rows: CompareRow[];
  /** The assets in the order of each row's values, with their color slots. */
  lines: { symbol: string; slot: number }[];
  intervalSeconds: number;
  /** Changes when a different chart is shown, which resets the zoom. */
  viewKey: string;
  theme: Theme;
  label: string;
  onHover: (index: number | null) => void;
}

interface Handles {
  chart: IChartApi;
  zero: ISeriesApi<"Line">;
  slots: ISeriesApi<"Line">[];
}

const PERCENT = {
  type: "custom",
  minMove: 0.01,
  formatter: (value: number) => formatPercent(value),
} as const;

export default function CompareChart(props: Props) {
  const { rows, lines, intervalSeconds, viewKey, theme, label, onHover } = props;
  const container = useRef<HTMLDivElement>(null);
  const handles = useRef<Handles | null>(null);
  const fitted = useRef("");

  useEffect(() => {
    if (!container.current) return;
    const chart = createChart(container.current, {
      autoSize: true,
      layout: {
        background: { color: "transparent" },
        fontFamily: "Martian Mono Variable",
      },
      rightPriceScale: { borderVisible: false },
      // Small enough that a month of hourly points fits on a phone.
      timeScale: { minBarSpacing: 0.05, secondsVisible: false },
      handleScroll: { vertTouchDrag: false },
    });
    const zero = chart.addSeries(LineSeries, {
      lineWidth: 1,
      priceFormat: PERCENT,
      lastValueVisible: false,
      priceLineVisible: false,
      crosshairMarkerVisible: false,
    });
    const slots = Array.from({ length: MAX_ASSETS }, () =>
      chart.addSeries(LineSeries, {
        lineWidth: 2,
        priceFormat: PERCENT,
        priceLineVisible: false,
      }),
    );
    chart.subscribeCrosshairMove(({ logical, point }) => {
      onHover(point && logical !== undefined ? logical : null);
    });
    handles.current = { chart, zero, slots };
    return () => {
      handles.current = null;
      fitted.current = "";
      chart.remove();
    };
  }, [onHover]);

  useEffect(() => {
    if (!handles.current) return;
    const { chart, zero, slots } = handles.current;
    const style = getComputedStyle(document.documentElement);
    const read = (name: string) => style.getPropertyValue(name).trim();
    const [muted, grid, raised] = [read("--muted"), read("--line"), read("--raised")];
    chart.applyOptions({
      layout: { textColor: muted, fontSize: 11 },
      grid: { vertLines: { visible: false }, horzLines: { color: grid } },
      crosshair: {
        vertLine: { color: muted, labelBackgroundColor: raised },
        horzLine: { color: muted, labelBackgroundColor: raised },
      },
      timeScale: { borderColor: grid, timeVisible: intervalSeconds < 86_400 },
    });
    const times = rows.map((row) => chartTime(row.time, intervalSeconds) as UTCTimestamp);
    zero.applyOptions({ color: muted });
    zero.setData(times.map((time) => ({ time, value: 0 })));
    slots.forEach((series, slot) => {
      const index = lines.findIndex((line) => line.slot === slot);
      series.applyOptions({
        color: read(`--series-${slot + 1}`),
        title: lines[index]?.symbol ?? "",
      });
      series.setData(
        index < 0
          ? []
          : rows.map((row, position) => ({
              time: times[position] as UTCTimestamp,
              value: row.values[index]?.pct ?? 0,
            })),
      );
    });
    if (fitted.current !== viewKey && rows.length > 0) {
      chart.timeScale().fitContent();
      fitted.current = viewKey;
    }
  }, [rows, lines, intervalSeconds, viewKey, theme]);

  return (
    <div
      ref={container}
      role="img"
      aria-label={`${label}. The same data is in the table below.`}
      className="h-[340px] sm:h-[460px]"
    />
  );
}
