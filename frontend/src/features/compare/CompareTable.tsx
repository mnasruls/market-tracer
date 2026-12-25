import { useState } from "react";
import { formatPercent } from "../../lib/format";
import { formatCandleTime } from "../detail/chartTime";
import type { CompareRow } from "./compareSeries";

interface Props {
  rows: CompareRow[];
  lines: { symbol: string }[];
  intervalSeconds: number;
}

/** The chart's data as text, newest first. Rendered only once opened. */
export function CompareTable({ rows, lines, intervalSeconds }: Props) {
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
                {lines.map(({ symbol }) => (
                  <th key={symbol} className="px-4 py-2">
                    {symbol}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.toReversed().map((row) => (
                <tr key={row.time} className="border-t border-line">
                  <th className="px-4 py-1.5 text-left font-normal">
                    {formatCandleTime(row.time, intervalSeconds)}
                  </th>
                  {row.values.map(({ pct }, index) => (
                    <td key={index} className="px-4 py-1.5">
                      {formatPercent(pct)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </details>
  );
}
