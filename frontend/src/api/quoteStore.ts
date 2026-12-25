import type { Quote } from "./types";

export type Connection = "connecting" | "open" | "lost";

type Listener = () => void;

/** The parts of EventSource the store uses, so tests can supply a fake. */
export interface EventStream {
  readyState: number;
  addEventListener(type: string, listener: (event: MessageEvent<string>) => void): void;
  close(): void;
}

const CLOSED = 2;
const MAX_RETRY_MS = 30_000;

/**
 * Holds the latest quotes from the server's event stream.
 *
 * Components subscribe per symbol, so one price update re-renders one card.
 */
export class QuoteStore {
  private quotes = new Map<string, Quote>();
  private connection: Connection = "connecting";
  private listeners = new Set<Listener>();
  private stream: EventStream | null = null;
  private retry: ReturnType<typeof setTimeout> | undefined;
  private attempts = 0;
  private readonly open: () => EventStream;

  constructor(open: () => EventStream) {
    this.open = open;
  }

  /** Connects and returns a function that disconnects. */
  start(): () => void {
    this.connect();
    return () => {
      clearTimeout(this.retry);
      this.stream?.close();
      this.stream = null;
    };
  }

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getQuote = (symbol: string): Quote | undefined => this.quotes.get(symbol);

  getConnection = (): Connection => this.connection;

  private connect() {
    const stream = this.open();
    this.stream = stream;
    stream.addEventListener("snapshot", (event) => {
      this.attempts = 0;
      this.connection = "open";
      for (const quote of JSON.parse(event.data) as Quote[]) {
        this.quotes.set(quote.symbol, quote);
      }
      this.emit();
    });
    stream.addEventListener("quote", (event) => {
      const quote = JSON.parse(event.data) as Quote;
      this.quotes.set(quote.symbol, quote);
      this.emit();
    });
    stream.addEventListener("error", () => {
      this.connection = "lost";
      this.emit();
      // The browser retries dropped connections itself, but gives up for good
      // when the server answers with an error status.
      if (stream.readyState === CLOSED) {
        stream.close();
        const delay = Math.min(1000 * 2 ** this.attempts, MAX_RETRY_MS);
        this.attempts += 1;
        clearTimeout(this.retry);
        this.retry = setTimeout(() => this.connect(), delay);
      }
    });
  }

  private emit() {
    for (const listener of this.listeners) listener();
  }
}
