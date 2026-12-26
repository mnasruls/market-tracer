import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Instrument } from "../../api/types";
import { instruments } from "../../test/fixtures";
import { WatchlistPage } from "./WatchlistPage";

const telkom: Instrument = {
  symbol: "TLKM",
  name: "Telkom Indonesia",
  asset_class: "id_stock",
  market: "idx",
  currency: "IDR",
  unit: "share",
  price_decimals: 0,
  history_basis: "spot",
};
const results = [
  {
    listing: "TLKM.JK",
    ticker: "TLKM",
    name: "Telkom Indonesia",
    market: "idx",
    added: false,
  },
  { listing: "BTC-USD", ticker: "BTC", name: "Bitcoin", market: "crypto", added: true },
];

let tracked: Instrument[];
let refusal: string | null;
let requests: string[];

const reply = (body: unknown, status = 200) =>
  Promise.resolve(new Response(status === 204 ? null : JSON.stringify(body), { status }));

beforeEach(() => {
  tracked = instruments;
  refusal = null;
  requests = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((url: string, { method = "GET", body }: RequestInit) => {
      const path = url.replace("/api/v1", "");
      if (method !== "GET") {
        requests.push([method, path, body].filter(Boolean).join(" "));
        if (refusal) return reply({ error: refusal }, 409);
      }
      if (method === "POST") {
        tracked = [...tracked, telkom];
        return reply(telkom, 201);
      }
      if (method === "DELETE") {
        tracked = tracked.filter((item) => !path.endsWith(`/${item.symbol}`));
        return reply(null, 204);
      }
      if (path === "/instruments") return reply(tracked);
      if (path === "/watchlist/search?q=telkom") return reply(results);
      return path.startsWith("/watchlist/search") ? reply([]) : reply({}, 500);
    }),
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter>
        <WatchlistPage />
      </MemoryRouter>
    </QueryClientProvider>,
  );
});
afterEach(() => vi.unstubAllGlobals());

async function searchFor(text: string) {
  await userEvent.type(await screen.findByRole("searchbox"), text);
  await userEvent.click(screen.getByRole("button", { name: "Search" }));
}

it("adds a search result and lists it", async () => {
  await searchFor("telkom");
  const found = await screen.findByRole("list", { name: "Search results" });
  expect(within(found).getByText("On your list")).toBeInTheDocument();
  await userEvent.click(
    within(found).getByRole("button", { name: "Add TLKM, Telkom Indonesia" }),
  );
  expect(await within(found).findByRole("link", { name: "TLKM" })).toHaveAttribute(
    "href",
    "/asset/TLKM",
  );
  expect(requests).toEqual(['POST /watchlist {"listing":"TLKM.JK"}']);
  expect(screen.getByRole("button", { name: "Remove TLKM" })).toBeInTheDocument();
});

it("explains why an asset was refused", async () => {
  refusal = "the maximum of 30 assets is reached";
  await searchFor("telkom");
  await userEvent.click(await screen.findByRole("button", { name: /^Add TLKM/ }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Could not add it: the maximum of 30 assets is reached.",
  );
});

it("says when nothing was found", async () => {
  await searchFor("zzz");
  expect(await screen.findByText(/Nothing found for “zzz”/)).toBeInTheDocument();
});

it("removes only after a second click", async () => {
  await userEvent.click(await screen.findByRole("button", { name: "Remove BTC" }));
  expect(requests).toEqual([]);
  await userEvent.click(
    screen.getByRole("button", { name: "Remove BTC and its alerts" }),
  );
  await vi.waitFor(() => expect(screen.queryByText("BTC")).not.toBeInTheDocument());
  expect(requests).toEqual(["DELETE /watchlist/BTC"]);
});

it("keeps an asset the server refuses to remove, and always gold", async () => {
  refusal = "it has transactions in your portfolio";
  await userEvent.click(await screen.findByRole("button", { name: "Remove BBRI" }));
  await userEvent.click(
    screen.getByRole("button", { name: "Remove BBRI and its alerts" }),
  );
  expect(await screen.findByRole("alert")).toHaveTextContent("it has transactions");
  expect(screen.getByRole("link", { name: "BBRI" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Remove XAU" })).not.toBeInTheDocument();
});
