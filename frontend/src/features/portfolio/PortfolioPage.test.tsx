import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Portfolio } from "../../api/portfolio";
import { instruments } from "../../test/fixtures";
import { PortfolioPage } from "./PortfolioPage";

const portfolio: Portfolio = {
  totals: {
    value: "540000000",
    cost: "400160000",
    unrealized: "139840000",
    unrealized_pct: "34.95",
    realized: "0",
    latest_change: "-1000",
    unpriced: ["BBRI"],
  },
  holdings: [
    {
      symbol: "BTC",
      quantity: "0.5",
      cost: "400160000",
      average_cost_native: "50020",
      realized: "0",
      valuation: {
        value: "540000000",
        price_native: "60000",
        unrealized: "139840000",
        unrealized_pct: "34.95",
        price_gain: "89820000",
        currency_gain: "50020000",
        latest_change: "-1000",
        share_pct: "100",
        status: "live",
        as_of: "2026-12-26T03:00:00Z",
      },
    },
  ],
  rate: { usd_idr: "18000", received_at: "2026-12-26T03:00:00Z", status: "live" },
  transactions: [
    {
      id: 7,
      symbol: "BTC",
      side: "buy",
      quantity: "0.5",
      price: "50000",
      currency: "USDT",
      fee: "10",
      usd_idr: "16000",
      traded_on: "2026-01-05",
      amount: "25010",
    },
  ],
};

const requests: { method: string; url: string; body: unknown }[] = [];

function show(replies: Record<string, { status: number; body?: unknown }> = {}) {
  const known: typeof replies = {
    "GET /portfolio": { status: 200, body: portfolio },
    "GET /instruments": { status: 200, body: instruments },
    "GET /portfolio/rate": { status: 200, body: { usd_idr: "16500" } },
    ...replies,
  };
  vi.stubGlobal(
    "fetch",
    vi.fn((url: string, init: RequestInit = {}) => {
      const method = init.method ?? "GET";
      requests.push({ method, url, body: init.body });
      const reply = known[`${method} ${url.replace("/api/v1", "").split("?")[0]}`];
      const text = reply?.body === undefined ? null : JSON.stringify(reply.body);
      return Promise.resolve(new Response(text, { status: reply?.status ?? 500 }));
    }),
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter>
        <PortfolioPage />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  requests.length = 0;
  localStorage.clear();
});
afterEach(() => vi.unstubAllGlobals());

it("shows value, both kinds of gain, and what is missing", async () => {
  show();
  const total = await screen.findByRole("region", { name: "Total" });
  expect(within(total).getByText("Rp540,000,000")).toBeInTheDocument();
  expect(within(total).getByText("+34.95%")).toBeInTheDocument();
  expect(within(total).getByText(/is missing: BBRI/)).toBeInTheDocument();
  expect(
    screen.getByText("Price +Rp89,820,000, currency +Rp50,020,000"),
  ).toBeInTheDocument();
});

it("hides every amount with one click and remembers it", async () => {
  show();
  await userEvent.click(await screen.findByRole("button", { name: "Hide amounts" }));
  expect(document.body).not.toHaveTextContent(/540,000,000|139,840,000|50,020|0\.5 BTC/);
  expect(screen.getAllByText("+34.95%").length).toBeGreaterThan(0);
  expect(localStorage.getItem("hide-amounts")).toBe("true");
});

it("fills in the exchange rate and saves a purchase", async () => {
  show({ "POST /portfolio/transactions": { status: 201 } });
  await userEvent.selectOptions(await screen.findByLabelText("Asset"), "XAU");
  await userEvent.type(screen.getByLabelText("Quantity (grams)"), "10");
  await userEvent.type(screen.getByLabelText("Price per gram"), "2.100.000");
  await waitFor(() =>
    expect(screen.getByLabelText("Rupiah per dollar that day")).toHaveValue("16500"),
  );
  expect(
    screen.getByText(/Buy 10 grams of Gold at Rp2,100,000 per gram/),
  ).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Save transaction" }));
  expect(await screen.findByText("Transaction saved.")).toBeInTheDocument();
  const body = requests.find((request) => request.method === "POST")?.body as string;
  expect(JSON.parse(body)).toMatchObject({
    symbol: "XAU",
    quantity: "10",
    price: "2100000",
    currency: "IDR",
    usd_idr: "16500",
  });
});

it("asks before deleting and explains a refusal", async () => {
  const error = "more BTC would be sold than was held at the time";
  show({ "DELETE /portfolio/transactions/7": { status: 400, body: { error } } });
  await userEvent.click(
    await screen.findByRole("button", { name: "Delete buy of Bitcoin on 5 Jan 2026" }),
  );
  expect(requests.some((request) => request.method === "DELETE")).toBe(false);
  await userEvent.click(screen.getByRole("button", { name: /^Confirm deleting/ }));
  expect(await screen.findByRole("alert")).toHaveTextContent(error);
});

it("reports what an import did", async () => {
  show({
    "POST /portfolio/import": { status: 200, body: { added: 2, already_recorded: 1 } },
  });
  const file = new File(["date,symbol"], "trades.csv", { type: "text/csv" });
  await screen.findByRole("button", { name: "Import CSV" });
  await userEvent.upload(screen.getByLabelText("CSV file"), file);
  expect(await screen.findByText("Added 2. Already recorded: 1.")).toBeInTheDocument();
});
