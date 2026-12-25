import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeStream } from "../test/fakeStream";
import { makeQuote } from "../test/fixtures";
import { QuoteStore } from "./quoteStore";

describe("QuoteStore", () => {
  let streams: FakeStream[];
  let store: QuoteStore;
  let stop: () => void;
  const latest = () => streams.at(-1) as FakeStream;

  beforeEach(() => {
    vi.useFakeTimers();
    streams = [];
    store = new QuoteStore(() => {
      streams.push(new FakeStream());
      return latest();
    });
    stop = store.start();
  });

  afterEach(() => {
    stop();
    vi.useRealTimers();
  });

  it("loads a snapshot and applies updates", () => {
    const listener = vi.fn();
    store.subscribe(listener);
    expect(store.getConnection()).toBe("connecting");
    latest().send("snapshot", [makeQuote(), makeQuote({ symbol: "ETH", price: "1" })]);
    expect(store.getConnection()).toBe("open");
    latest().send("quote", makeQuote({ price: "50000" }));
    expect(store.getQuote("BTC")?.price).toBe("50000");
    expect(store.getQuote("ETH")?.price).toBe("1");
    expect(listener).toHaveBeenCalledTimes(2);
  });

  it("leaves reconnecting to the browser after a dropped connection", () => {
    latest().readyState = 0;
    latest().send("error");
    vi.advanceTimersByTime(60_000);
    expect(store.getConnection()).toBe("lost");
    expect(streams).toHaveLength(1);
    latest().send("snapshot", []);
    expect(store.getConnection()).toBe("open");
  });

  it("reconnects with growing delays when the browser gives up", () => {
    const refuse = () => {
      latest().readyState = 2;
      latest().send("error");
    };
    refuse();
    vi.advanceTimersByTime(1000);
    expect(streams).toHaveLength(2);
    refuse();
    vi.advanceTimersByTime(1000);
    expect(streams).toHaveLength(2);
    vi.advanceTimersByTime(1000);
    expect(streams).toHaveLength(3);
  });

  it("stops retrying once stopped", () => {
    latest().readyState = 2;
    latest().send("error");
    stop();
    vi.advanceTimersByTime(60_000);
    expect(streams).toHaveLength(1);
    expect(latest().closed).toBe(true);
  });
});
