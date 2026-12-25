import type { Quote } from "../api/types";
import { direction, formatSigned } from "../lib/format";
import { TrendIcon } from "./TrendIcon";

const COLOR = { up: "text-up", down: "text-down", flat: "text-muted" };

/** Price change with an arrow, so direction never depends on color alone. */
export function Change({ quote, decimals }: { quote: Quote; decimals: number }) {
  if (quote.change_pct === null)
    return <span className="text-muted">No change data</span>;
  const trend = direction(quote.change_pct);
  return (
    <span className={`figures inline-flex items-center gap-1.5 ${COLOR[trend]}`}>
      <TrendIcon trend={trend} />
      {formatSigned(quote.change_pct, 2)}%
      {quote.change !== null && <span>{formatSigned(quote.change, decimals)}</span>}
    </span>
  );
}
