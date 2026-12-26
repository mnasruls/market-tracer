import { useQuery } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import type { Instrument } from "../../api/types";
import { searchQuery, useAddAsset, type FoundAsset } from "../../api/watchlist";
import { BUTTON, MARKET_LABEL } from "./labels";

export function AssetSearch({ instruments }: { instruments: Instrument[] }) {
  const [typed, setTyped] = useState("");
  const [text, setText] = useState("");
  const [added, setAdded] = useState<Record<string, string>>({});
  const search = useQuery(searchQuery(text));

  const submit = (event: FormEvent) => {
    event.preventDefault();
    setAdded({});
    setText(typed.trim());
    if (typed.trim() === text && search.isError) void search.refetch();
  };
  // An answer can be older than a change made on this page.
  const symbolOf = (found: FoundAsset) => {
    const symbol = added[found.listing];
    return symbol && instruments.some((item) => item.symbol === symbol)
      ? symbol
      : undefined;
  };

  return (
    <section
      aria-label="Add an asset"
      className="mt-4 rounded-xl border border-line bg-surface p-4 sm:p-5"
    >
      <form onSubmit={submit} role="search" className="flex flex-wrap items-end gap-3">
        <label className="grid min-w-0 flex-1 basis-60 gap-1 text-sm">
          Find a stock or coin
          <input
            type="search"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            maxLength={40}
            autoComplete="off"
            placeholder="Telkom, AAPL, Cardano"
            className="min-h-10 rounded-lg border border-line bg-bg px-3"
          />
        </label>
        <button
          type="submit"
          disabled={!typed.trim() || search.isFetching}
          className="min-h-10 rounded-lg bg-gold px-4 font-medium text-bg disabled:cursor-not-allowed disabled:opacity-50"
        >
          {search.isFetching ? "Searching" : "Search"}
        </button>
      </form>
      <p className="mt-2 text-sm text-muted">
        Indonesian stocks, US stocks and ETFs, and coins that trade on Binance. Stock
        prices are delayed.
      </p>
      {search.isError && (
        <p role="alert" className="mt-3 text-sm">
          The search did not work. Use letters and digits only, or try again in a minute.
        </p>
      )}
      {search.data?.length === 0 && (
        <p role="status" className="mt-3 text-sm">
          Nothing found for “{text}”. Try the ticker, such as TLKM.
        </p>
      )}
      {search.data && search.data.length > 0 && (
        <ul aria-label="Search results" className="mt-4 border-t border-line">
          {search.data.map((found) => (
            <Result
              key={found.listing}
              found={found}
              symbol={symbolOf(found)}
              onAdded={(symbol) =>
                setAdded((previous) => ({ ...previous, [found.listing]: symbol }))
              }
            />
          ))}
        </ul>
      )}
    </section>
  );
}

function Result(props: {
  found: FoundAsset;
  symbol: string | undefined;
  onAdded: (symbol: string) => void;
}) {
  const { found, symbol, onAdded } = props;
  const add = useAddAsset();
  return (
    <li className="border-b border-line py-3 last:border-b-0 last:pb-0">
      <div className="flex items-center gap-4">
        <div className="mr-auto min-w-0">
          <p className="font-semibold">{found.ticker}</p>
          <p className="text-sm text-muted">
            {found.name}, {MARKET_LABEL[found.market]}
          </p>
        </div>
        {symbol ? (
          <p role="status" className="text-right text-sm">
            Added as{" "}
            <Link to={`/asset/${symbol}`} className="text-gold underline">
              {symbol}
            </Link>
          </p>
        ) : found.added && !add.isSuccess ? (
          <p className="text-sm text-muted">On your list</p>
        ) : (
          <button
            type="button"
            aria-label={`Add ${found.ticker}, ${found.name}`}
            disabled={add.isPending}
            onClick={() =>
              add.mutate(found.listing, { onSuccess: (item) => onAdded(item.symbol) })
            }
            className={BUTTON}
          >
            {add.isPending ? "Checking" : "Add"}
          </button>
        )}
      </div>
      {add.isError && (
        <p role="alert" className="mt-2 text-sm">
          Could not add it: {add.error.message}.
        </p>
      )}
    </li>
  );
}
