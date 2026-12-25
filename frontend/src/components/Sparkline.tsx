import type { Direction } from "../lib/format";

const WIDTH = 200;
const HEIGHT = 48;
const PAD = 4;
const STROKE: Record<Direction, string> = {
  up: "text-up",
  down: "text-down",
  flat: "text-muted",
};

/** Maps values onto the drawing area. Exported for tests. */
export function sparkPoints(values: number[]): [number, number][] {
  const low = Math.min(...values);
  const span = Math.max(...values) - low;
  return values.map((value, index) => [
    (index / (values.length - 1)) * (WIDTH - PAD * 2) + PAD,
    span === 0 ? HEIGHT / 2 : HEIGHT - PAD - ((value - low) / span) * (HEIGHT - PAD * 2),
  ]);
}

/** A decorative trend line. The numbers beside it carry the information. */
export function Sparkline({ values, trend }: { values: string[]; trend: Direction }) {
  if (values.length < 2) return <div className="h-12" aria-hidden="true" />;
  const points = sparkPoints(values.map(Number));
  const line = points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  return (
    <svg
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      preserveAspectRatio="none"
      className={`h-12 w-full ${STROKE[trend]}`}
      aria-hidden="true"
    >
      <polygon
        points={`${PAD},${HEIGHT} ${line} ${WIDTH - PAD},${HEIGHT}`}
        fill="currentColor"
        opacity="0.1"
      />
      <polyline
        points={line}
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinejoin="round"
        strokeLinecap="round"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}
