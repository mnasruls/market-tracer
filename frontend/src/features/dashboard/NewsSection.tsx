import { useState } from "react";
import type { AssetClass, Instrument } from "../../api/types";
import { NewsList } from "../../components/NewsList";

const FILTERS: { label: string; value: AssetClass | null }[] = [
  { label: "All", value: null },
  { label: "Banks", value: "id_bank" },
  { label: "Indonesian stocks", value: "id_stock" },
  { label: "Crypto", value: "crypto" },
  { label: "US stocks", value: "us_stock" },
  { label: "Gold", value: "gold" },
];

export function NewsSection({ instruments }: { instruments: Instrument[] }) {
  const [chosen, setSelected] = useState<AssetClass | null>(null);
  const tracked = (value: AssetClass | null) =>
    value === null || instruments.some((item) => item.asset_class === value);
  const selected = tracked(chosen) ? chosen : null;
  return (
    <section className="mt-10" aria-labelledby="news-heading">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <h2 id="news-heading" className="text-lg font-semibold">
          News that can move prices
        </h2>
        <div role="group" aria-label="Asset class" className="flex flex-wrap gap-1.5">
          {FILTERS.filter(({ value }) => tracked(value)).map(({ label, value }) => (
            <button
              key={label}
              type="button"
              aria-pressed={value === selected}
              onClick={() => setSelected(value)}
              className={`min-h-9 rounded-lg border px-3 text-sm font-medium ${value === selected ? "border-gold bg-gold text-bg" : "border-line text-muted hover:text-ink"}`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>
      <NewsList filter={selected && { asset_class: selected }} />
    </section>
  );
}
