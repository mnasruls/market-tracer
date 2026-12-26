import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { App } from "../../App";
import { QuotesProvider } from "../../api/quotes";
import { QuoteStore } from "../../api/quoteStore";
import { FakeStream } from "../../test/fakeStream";
import type { Story } from "../../api/types";
import { instruments, makeQuote, markets } from "../../test/fixtures";
import { dayBars } from "./MarketHours";

let stream: FakeStream;

function show(responses: Record<string, unknown>) {
  vi.stubGlobal(
    "fetch",
    vi.fn((url: string) => {
      const body = responses[url.replace("/api/v1", "")];
      return Promise.resolve(
        new Response(JSON.stringify(body), { status: body ? 200 : 500 }),
      );
    }),
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <QuotesProvider store={new QuoteStore(() => stream)}>
        <MemoryRouter>
          <App />
        </MemoryRouter>
      </QuotesProvider>
    </QueryClientProvider>,
  );
}

const story: Story = {
  title: "Bitcoin faces the quantum threat",
  url: "https://news.example/1",
  publisher: "Example",
  topics: ["quantum"],
  symbols: ["BTC"],
  published_at: "2026-12-25T00:00:00Z",
};
const summary = {
  day: "2026-12-26",
  created_at: "2026-12-26T00:16:00Z",
  overview: { text: "Fund flows lead the news.", sources: [] },
  assets: [],
  coming_up: null,
};
const healthy = {
  "/instruments": instruments,
  "/markets": markets,
  "/sparklines": {},
  "/features": { personal: false },
  "/events": { upcoming: [], past_dividends: [], missing: [] },
  "/news": [story],
  "/news?asset_class=gold": [],
};
const card = (symbol: string) =>
  screen.getByRole("link", { name: symbol }).closest("li") as HTMLElement;

beforeEach(() => {
  stream = new FakeStream();
});
afterEach(() => vi.unstubAllGlobals());

it("updates a price as events arrive", async () => {
  show(healthy);
  await screen.findByRole("link", { name: "BTC" });
  expect(within(card("BTC")).getByText("Waiting for a price")).toBeInTheDocument();

  act(() => stream.send("snapshot", [makeQuote()]));
  expect(within(card("BTC")).getByText("49,511.94")).toBeInTheDocument();
  expect(within(card("BTC")).getByText("Live")).toBeInTheDocument();
  expect(within(card("BTC")).getByText("past 24 hours")).toBeInTheDocument();

  act(() => stream.send("quote", makeQuote({ price: "50000" })));
  expect(within(card("BTC")).getByText("50,000.00")).toHaveClass("tick-up");
});

it("labels delayed stocks and converts gold", async () => {
  show(healthy);
  await screen.findByRole("link", { name: "BBRI" });
  const converted = { price: "2154471", currency: "IDR", unit: "gram", rate: "18425" };
  act(() =>
    stream.send("snapshot", [
      makeQuote({ symbol: "BBRI", price: "2990", status: "delayed", source: "yahoo" }),
      makeQuote({ symbol: "XAU", price: "3636.99", change: null, converted }),
    ]),
  );
  expect(within(card("BBRI")).getByText("Rp2,990")).toBeInTheDocument();
  expect(within(card("BBRI")).getByText("Delayed")).toBeInTheDocument();
  expect(within(card("XAU")).getByText("Rp2,154,471")).toBeInTheDocument();
});

it("never shows Live while disconnected", async () => {
  show(healthy);
  await screen.findByRole("link", { name: "BTC" });
  act(() => stream.send("snapshot", [makeQuote()]));
  act(() => stream.send("error"));
  expect(screen.getByRole("alert")).toHaveTextContent("Connection lost");
  expect(within(card("BTC")).getByText("Stale")).toBeInTheDocument();
  expect(screen.queryByText("Live")).not.toBeInTheDocument();
});

it("moves pinned assets to their own section", async () => {
  show(healthy);
  await userEvent.click(await screen.findByRole("button", { name: "Pin Gold" }));
  const pinned = screen.getByRole("region", { name: "Pinned" });
  expect(within(pinned).getByRole("link", { name: "XAU" })).toBeInTheDocument();
  expect(screen.getAllByRole("link", { name: "XAU" })).toHaveLength(1);
});

it("offers a retry when loading fails", async () => {
  show({});
  expect(await screen.findByText("Could not load the price list.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
});

it("clips sessions to the viewer's day", () => {
  const midnight = Date.parse("2026-12-26T00:00:00Z");
  const session = (open: string, close: string) => ({ open, close });
  expect(
    dayBars(
      [
        session("2026-12-25T18:00:00Z", "2026-12-26T06:00:00Z"),
        session("2026-12-26T12:00:00Z", "2026-12-26T18:00:00Z"),
        session("2026-12-27T12:00:00Z", "2026-12-27T18:00:00Z"),
      ],
      midnight,
    ),
  ).toEqual([
    { left: 0, width: 25 },
    { left: 50, width: 25 },
  ]);
});

it("filters news by asset class", async () => {
  show(healthy);
  const link = await screen.findByRole("link", {
    name: /Bitcoin faces the quantum threat/,
  });
  expect(link).toHaveAttribute("rel", "noopener noreferrer");
  expect(screen.getByText("Quantum computing")).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Gold" }));
  expect(
    await screen.findByText("No price-moving news found recently"),
  ).toBeInTheDocument();
});

it("shows the morning brief when there is one, and prices without it", async () => {
  show({ ...healthy, "/summary": summary });
  expect(await screen.findByText("Fund flows lead the news.")).toBeInTheDocument();
  cleanup();
  show(healthy);
  expect(await screen.findByRole("link", { name: "BTC" })).toBeInTheDocument();
  expect(screen.queryByText("Morning brief")).not.toBeInTheDocument();
});

it("links to the watchlist only when it can be changed", async () => {
  show(healthy);
  await screen.findByRole("link", { name: "BTC" });
  const link = () => screen.queryByRole("link", { name: "Add or remove assets" });
  expect(link()).not.toBeInTheDocument();
  cleanup();
  show({ ...healthy, "/features": { personal: true } });
  await vi.waitFor(() => expect(link()).toHaveAttribute("href", "/watchlist"));
});
