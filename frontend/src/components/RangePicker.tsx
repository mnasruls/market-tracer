import type { Range } from "../api/types";

export const RANGE_NAME: Record<Range, string> = {
  "1d": "1 day",
  "1w": "1 week",
  "1m": "1 month",
  "1y": "1 year",
  "5y": "5 years",
};

export function RangePicker(props: {
  ranges: readonly Range[];
  value: Range;
  onChange: (range: Range) => void;
}) {
  return (
    <div
      role="group"
      aria-label="Chart range"
      className="flex rounded-lg border border-line p-1"
    >
      {props.ranges.map((option) => (
        <button
          key={option}
          type="button"
          aria-pressed={option === props.value}
          title={RANGE_NAME[option]}
          onClick={() => props.onChange(option)}
          className={`min-h-9 rounded-md px-3.5 text-sm font-medium uppercase ${option === props.value ? "bg-gold text-bg" : "text-muted hover:text-ink"}`}
        >
          {option}
        </button>
      ))}
    </div>
  );
}
