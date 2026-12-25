import type { Outlook } from "../../api/types";

interface Props {
  outlook: Outlook;
  price: (value: string) => string;
}

/** The typical range drawn against the recent low and high. */
export function RangeBar({ outlook, price }: Props) {
  const { range_low, range_high, support, resistance, close } = outlook;
  const values = [range_low, range_high, support, resistance].map(Number);
  const low = Math.min(...values);
  const span = Math.max(...values) - low || 1;
  const at = (value: string) => ((Number(value) - low) / span) * 100;
  const facts: [string, string][] = [
    ["Range low", range_low],
    ["Last close", close],
    ["Range high", range_high],
    ["20-day low (support)", support],
    ["20-day high (resistance)", resistance],
  ];
  return (
    <>
      <div className="relative mx-1 mt-4 h-5" aria-hidden="true">
        <span className="absolute inset-x-0 top-1/2 h-px bg-line" />
        <span
          className="absolute inset-y-1 rounded-sm bg-gold/45"
          style={{
            left: `${at(range_low)}%`,
            width: `${at(range_high) - at(range_low)}%`,
          }}
        />
        {[support, resistance].map((level) => (
          <span
            key={level}
            className="absolute inset-y-0 w-0.5 -translate-x-1/2 bg-muted"
            style={{ left: `${at(level)}%` }}
          />
        ))}
        <span
          className="absolute top-1/2 size-3 -translate-1/2 rounded-full border-2 border-surface bg-ink"
          style={{ left: `${at(close)}%` }}
        />
      </div>
      <dl className="mt-3 grid grid-cols-2 gap-x-4 gap-y-2.5 text-sm sm:grid-cols-3">
        {facts.map(([label, value]) => (
          <div key={label}>
            <dt className="text-muted">{label}</dt>
            <dd className="font-medium">{price(value)}</dd>
          </div>
        ))}
      </dl>
    </>
  );
}
