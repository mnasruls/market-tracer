import {
  createContext,
  useContext,
  useEffect,
  useSyncExternalStore,
  type ReactNode,
} from "react";
import type { Connection, QuoteStore } from "./quoteStore";
import type { Quote } from "./types";

const StoreContext = createContext<QuoteStore | null>(null);

export function QuotesProvider({
  store,
  children,
}: {
  store: QuoteStore;
  children: ReactNode;
}) {
  useEffect(() => store.start(), [store]);
  return <StoreContext value={store}>{children}</StoreContext>;
}

function useStore(): QuoteStore {
  const store = useContext(StoreContext);
  if (!store) throw new Error("QuotesProvider is missing");
  return store;
}

export function useConnection(): Connection {
  const store = useStore();
  return useSyncExternalStore(store.subscribe, store.getConnection);
}

/** The latest quote. While disconnected it is reported as stale. */
export function useQuote(symbol: string): Quote | undefined {
  const store = useStore();
  const quote = useSyncExternalStore(store.subscribe, () => store.getQuote(symbol));
  const connection = useConnection();
  if (quote && connection === "lost") return { ...quote, status: "stale" };
  return quote;
}
