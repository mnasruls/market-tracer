import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import { instrumentsQuery } from "../../api/client";
import type { Instrument } from "../../api/types";
import { useRemoveAsset } from "../../api/watchlist";
import { LoadError } from "../../components/LoadError";
import { AssetSearch } from "./AssetSearch";
import { BUTTON, MARKET_LABEL } from "./labels";

const MAX_ASSETS = 30;

export function WatchlistPage() {
  const instruments = useQuery(instrumentsQuery);
  if (instruments.isPending) {
    return <div role="status" aria-label="Loading assets" className="min-h-screen" />;
  }
  if (instruments.isError) {
    return <LoadError what="your assets" onRetry={() => void instruments.refetch()} />;
  }
  const list = instruments.data;
  return (
    <>
      <title>Watchlist | Market Tracer</title>
      <h1 className="mt-2 text-2xl font-semibold">Your watchlist</h1>
      <AssetSearch instruments={list} />
      <h2 className="mt-9 mb-3 text-lg font-semibold">
        Tracked assets{" "}
        <span className="text-sm font-normal text-muted">
          {list.length} of {MAX_ASSETS}
        </span>
      </h2>
      <ul className="rounded-xl border border-line bg-surface px-4 sm:px-5">
        {list.map((item) => (
          <AssetRow key={item.symbol} instrument={item} />
        ))}
      </ul>
    </>
  );
}

function AssetRow({ instrument }: { instrument: Instrument }) {
  const { symbol, name, market } = instrument;
  const [asking, setAsking] = useState(false);
  const remove = useRemoveAsset();
  return (
    <li className="border-b border-line py-3 last:border-b-0">
      <div
        className={`flex items-center gap-x-4 gap-y-2 ${asking || market === "gold" ? "flex-wrap" : ""}`}
      >
        <div className="mr-auto min-w-0">
          <Link to={`/asset/${symbol}`} className="font-semibold hover:text-gold">
            {symbol}
          </Link>
          <p className="text-sm text-muted">
            {market === "gold" ? "Price per ounce" : `${name}, ${MARKET_LABEL[market]}`}
          </p>
        </div>
        {market === "gold" ? (
          <p className="text-sm text-muted">Always tracked, for the exchange rate</p>
        ) : asking ? (
          <div className="flex gap-2">
            <button
              type="button"
              autoFocus
              disabled={remove.isPending}
              onClick={() => remove.mutate(symbol, { onError: () => setAsking(false) })}
              className={BUTTON}
            >
              Remove {symbol} and its alerts
            </button>
            <button type="button" onClick={() => setAsking(false)} className={BUTTON}>
              Keep
            </button>
          </div>
        ) : (
          <button
            type="button"
            aria-label={`Remove ${symbol}`}
            onClick={() => setAsking(true)}
            className={BUTTON}
          >
            Remove
          </button>
        )}
      </div>
      {remove.isError && (
        <p role="alert" className="mt-2 text-sm">
          Could not remove it: {remove.error.message}.
        </p>
      )}
    </li>
  );
}
