import { useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { instrumentsQuery } from "../../api/client";
import { portfolioQuery, type Portfolio } from "../../api/portfolio";
import { LoadError } from "../../components/LoadError";
import { formatAsOf, formatPrice } from "../../lib/format";
import { useHiddenAmounts } from "../../lib/storage";
import { useNow } from "../../lib/useNow";
import { amounts } from "./amounts";
import { Gain, Holdings } from "./Holdings";
import { TradeForm } from "./TradeForm";
import { Transactions } from "./Transactions";

export function PortfolioPage() {
  const portfolio = useQuery(portfolioQuery);
  const instruments = useQuery(instrumentsQuery);
  const [hidden, toggleHidden] = useHiddenAmounts();
  if (portfolio.isPending || instruments.isPending) {
    return <div role="status" aria-label="Loading portfolio" className="min-h-[70vh]" />;
  }
  if (!portfolio.data || !instruments.data) {
    const retry = () => void Promise.all([portfolio.refetch(), instruments.refetch()]);
    return <LoadError what="your portfolio" onRetry={retry} />;
  }
  const { holdings, transactions } = portfolio.data;
  const format = amounts(hidden);
  return (
    <>
      <title>Portfolio | Market Tracer</title>
      <div className="mt-2 flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-2xl font-semibold">Portfolio</h1>
        <button
          type="button"
          aria-pressed={hidden}
          onClick={toggleHidden}
          className="min-h-9 rounded-lg border border-line px-3 text-sm font-medium hover:bg-raised"
        >
          {hidden ? "Show amounts" : "Hide amounts"}
        </button>
      </div>
      {portfolio.isError && (
        <p
          role="alert"
          className="mt-3 rounded-lg border border-down/50 bg-down/10 px-4 py-3"
        >
          Could not refresh. These values may be out of date.
        </p>
      )}
      {holdings.length > 0 ? (
        <>
          <Summary portfolio={portfolio.data} format={format} />
          <Section title="Holdings">
            <Holdings
              holdings={holdings}
              instruments={instruments.data}
              format={format}
            />
          </Section>
        </>
      ) : (
        <p className="mt-4 text-muted">
          Record what you bought, and its value in Rupiah appears here.
        </p>
      )}
      <Section title="Add a transaction">
        <TradeForm instruments={instruments.data} />
      </Section>
      <Section title="Transactions">
        <Transactions
          transactions={transactions}
          instruments={instruments.data}
          format={format}
        />
      </Section>
      <p className="mt-8 max-w-prose text-sm text-muted">
        Profit uses the average cost method and leaves out tax and dividends. One USDT
        counts as one dollar. Gold uses the world spot price, not a shop's price, which is
        usually higher to buy and lower to sell.
      </p>
    </>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="mt-9">
      <h2 className="mb-3 text-lg font-semibold">{title}</h2>
      {children}
    </section>
  );
}

function Summary(props: { portfolio: Portfolio; format: ReturnType<typeof amounts> }) {
  const { totals, rate } = props.portfolio;
  const { format } = props;
  const now = useNow();
  return (
    <section aria-label="Total">
      <p className="figures mt-4 text-3xl font-semibold sm:text-5xl">
        {format.rupiah(totals.value)}
      </p>
      <dl className="mt-5 grid gap-x-8 gap-y-4 min-[420px]:grid-cols-2 lg:grid-cols-4">
        <Fact label="Profit on what you hold">
          <Gain value={totals.unrealized} pct={totals.unrealized_pct} format={format} />
        </Fact>
        <Fact label="Profit from sales">
          <Gain value={totals.realized} format={format} />
        </Fact>
        <Fact label="Latest change">
          <Gain value={totals.latest_change} format={format} />
          <p className="text-xs text-muted">
            Since the previous close, or 24 hours for crypto
          </p>
        </Fact>
        <Fact label="Cost">
          <span className="figures">{format.rupiah(totals.cost)}</span>
        </Fact>
      </dl>
      {totals.unpriced.length > 0 && (
        <p className="mt-4 rounded-lg border border-gold/50 bg-gold/10 px-4 py-3 text-sm">
          Not in the total, because a price or exchange rate is missing:{" "}
          {totals.unpriced.join(", ")}.
        </p>
      )}
      {rate && (
        <p className="mt-4 text-sm text-muted">
          One dollar is {formatPrice(rate.usd_idr, "IDR", 0)}, updated{" "}
          {formatAsOf(rate.received_at, now)}
          {rate.status === "stale" && " (out of date)"}.
        </p>
      )}
    </section>
  );
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <dt className="text-sm text-muted">{label}</dt>
      <dd className="mt-0.5">{children}</dd>
    </div>
  );
}
