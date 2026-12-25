import type { Status } from "../api/types";
import { STATUS_LABEL } from "../lib/format";

const STYLE: Record<Status, { badge: string; dot: string }> = {
  live: { badge: "border-up/50 text-ink", dot: "bg-up" },
  delayed: { badge: "border-gold/50 text-ink", dot: "border-2 border-gold" },
  closed: { badge: "border-line text-muted", dot: "bg-muted" },
  stale: { badge: "border-down/60 text-ink", dot: "rotate-45 rounded-none bg-down" },
};

const HINT: Record<Status, string> = {
  live: "Prices arrive as they happen",
  delayed: "The source publishes prices late, by about 10 minutes for IDX",
  closed: "The market is closed. This is the last price",
  stale: "No recent update from the source",
};

export function StatusBadge({ status }: { status: Status }) {
  const { badge, dot } = STYLE[status];
  return (
    <span
      title={HINT[status]}
      className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs ${badge}`}
    >
      <span className={`size-1.5 rounded-full ${dot}`} aria-hidden="true" />
      {STATUS_LABEL[status]}
    </span>
  );
}
