import type { Direction } from "../lib/format";

const PATH: Record<Direction, string> = {
  up: "M5 1.5 9 8.5H1z",
  down: "M5 8.5 1 1.5h8z",
  flat: "M1 4h8v2H1z",
};

export function TrendIcon({
  trend,
  className = "",
}: {
  trend: Direction;
  className?: string;
}) {
  return (
    <svg
      viewBox="0 0 10 10"
      className={`size-2.5 shrink-0 ${className}`}
      aria-hidden="true"
    >
      <path d={PATH[trend]} fill="currentColor" />
    </svg>
  );
}
