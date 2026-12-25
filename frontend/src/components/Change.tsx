import type { Quote } from "../api/types";
import { direction, formatSigned } from "../lib/format";

const STYLE = {
  up: { color: "text-up", path: "M5 1.5 9 8.5H1z" },
  down: { color: "text-down", path: "M5 8.5 1 1.5h8z" },
  flat: { color: "text-muted", path: "M1 4h8v2H1z" },
};

/** Price change with an arrow, so direction never depends on color alone. */
export function Change({ quote, decimals }: { quote: Quote; decimals: number }) {
  if (quote.change_pct === null)
    return <span className="text-muted">No change data</span>;
  const { color, path } = STYLE[direction(quote.change_pct)];
  return (
    <span className={`figures inline-flex items-center gap-1.5 ${color}`}>
      <svg viewBox="0 0 10 10" className="size-2.5" aria-hidden="true">
        <path d={path} fill="currentColor" />
      </svg>
      {formatSigned(quote.change_pct, 2)}%
      {quote.change !== null && <span>{formatSigned(quote.change, decimals)}</span>}
    </span>
  );
}
