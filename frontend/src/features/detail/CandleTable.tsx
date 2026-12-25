import { useState } from "react";
import type { Candle } from "../../api/types";
import { formatCompact, formatPrice } from "../../lib/format";
import { formatCandleTime } from "./chartTime";

const TITLES = ["Open", "High", "Low", "Close", "Volume"];

interface Props {
  candles: Candle[];
  /** Notes on single candles, by candle time. */
  marks: Map<number, string>;
  intervalSeconds: number;
  currency: string;
  decimals: number;
}

/** The chart's data as text, newest first. Rendered only once opened. */
export function CandleTable(props: Props) {
  const { candles, marks, intervalSeconds, currency, decimals } = props;
  const [open, setOpen] = useState(false);
  return (
    <details
      className="mt-4 rounded-xl border border-line"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary className="cursor-pointer px-4 py-3 text-sm font-medium">
        Show as table
      </summary>
      {open && (
        <div className="max-h-96 overflow-auto border-t border-line" tabIndex={0}>
          <table className="figures w-full text-right text-xs whitespace-nowrap">
            <thead className="sticky top-0 bg-raised font-sans">
              <tr>
                <th className="px-4 py-2 text-left">Time</th>
                {TITLES.map((title) => (
                  <th key={title} className="px-4 py-2">
                    {title}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {candles.toReversed().map((candle) => (
                <tr key={candle.time} className="border-t border-line">
                  <th className="px-4 py-1.5 text-left font-normal">
                    {formatCandleTime(candle.time, intervalSeconds)}
                    {marks.has(candle.time) && (
                      <span className="block font-sans text-muted">
                        {marks.get(candle.time)}
                      </span>
                    )}
                  </th>
                  {[candle.open, candle.high, candle.low, candle.close].map(
                    (value, index) => (
                      <td key={index} className="px-4 py-1.5">
                        {formatPrice(value, currency, decimals)}
                      </td>
                    ),
                  )}
                  <td className="px-4 py-1.5">{formatCompact(candle.volume)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </details>
  );
}
