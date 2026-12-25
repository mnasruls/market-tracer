import { useQuery } from "@tanstack/react-query";
import { summaryQuery } from "../../api/summary";
import { instrumentsQuery, marketsQuery, sparklinesQuery } from "../../api/client";
import type { AssetClass, Instrument } from "../../api/types";
import { LoadError } from "../../components/LoadError";
import { usePins } from "../../lib/storage";
import { useNow } from "../../lib/useNow";
import { ComingUp } from "../events/ComingUp";
import { MorningBrief } from "../summary/MorningBrief";
import { MarketHours } from "./MarketHours";
import { NewsSection } from "./NewsSection";
import { QuoteCard } from "./QuoteCard";

const GROUPS: { title: string; classes: AssetClass[] }[] = [
  { title: "Indonesian banks", classes: ["id_bank"] },
  { title: "Crypto", classes: ["crypto"] },
  { title: "US stocks and gold", classes: ["us_stock", "gold"] },
];

export function Dashboard() {
  const instruments = useQuery(instrumentsQuery);
  const markets = useQuery(marketsQuery);
  const sparklines = useQuery(sparklinesQuery);
  const summary = useQuery(summaryQuery);
  const [pins, togglePin] = usePins();
  const now = useNow();

  // The first answer decides whether there is a brief, so the page does not
  // jump. Prices do not wait any longer than that.
  const briefUnknown = summary.isPending && summary.failureCount === 0;
  if (instruments.isPending || briefUnknown) return <Loading />;
  if (instruments.isError) {
    return <LoadError what="the price list" onRetry={() => void instruments.refetch()} />;
  }

  const all = instruments.data;
  const pinned = pins.flatMap((pin) => all.find((item) => item.symbol === pin) ?? []);
  const sections = [
    { title: "Pinned", items: pinned },
    ...GROUPS.map(({ title, classes }) => ({
      title,
      items: all.filter(
        (item) => classes.includes(item.asset_class) && !pins.includes(item.symbol),
      ),
    })),
  ];
  const card = (item: Instrument) => (
    <QuoteCard
      key={item.symbol}
      instrument={item}
      closes={sparklines.data?.[item.symbol] ?? []}
      pinned={pins.includes(item.symbol)}
      onTogglePin={() => togglePin(item.symbol)}
      now={now}
    />
  );

  return (
    <>
      <h1 className="sr-only">Market prices</h1>
      {markets.data ? (
        <MarketHours markets={markets.data} now={now} />
      ) : (
        <div className="h-[212px] rounded-xl bg-surface" />
      )}
      {summary.data && (
        <MorningBrief summary={summary.data} instruments={all} now={now} />
      )}
      <ComingUp instruments={all} />
      {sections
        .filter(({ items }) => items.length > 0)
        .map(({ title, items }) => (
          <section key={title} className="mt-9" aria-label={title}>
            <h2 className="mb-3 text-lg font-semibold">{title}</h2>
            <ul
              className={`grid gap-3 sm:grid-cols-2 ${items.length > 2 ? "lg:grid-cols-4" : ""}`}
            >
              {items.map(card)}
            </ul>
          </section>
        ))}
      <NewsSection />
    </>
  );
}

function Loading() {
  return (
    <div role="status" aria-label="Loading prices">
      <div className="h-[212px] rounded-xl bg-surface" />
      <div className="mt-16 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {Array.from({ length: 8 }, (_, index) => (
          <div key={index} className="h-[218px] animate-pulse rounded-xl bg-surface" />
        ))}
      </div>
    </div>
  );
}
