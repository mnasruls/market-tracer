import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { Outlook } from "../../api/types";
import { instruments } from "../../test/fixtures";
import { OutlookPanel } from "./OutlookPanel";

const outlook: Outlook = {
  lean: "up",
  horizon_days: 5,
  as_of: "2026-12-24T00:00:00Z",
  close: "49212.94",
  signals: [
    { name: "Long-term trend", vote: "up", reason: "Price is above its average" },
  ],
  range_low: "44383.85",
  range_high: "54567.45",
  support: "40832.87",
  resistance: "51100.24",
  track_record: null,
};

function show(value: Outlook | null) {
  const body = JSON.stringify({ symbol: "BTC", price_basis: "spot", outlook: value });
  vi.stubGlobal("fetch", () => Promise.resolve(new Response(body)));
  const bitcoin = instruments.find((item) => item.symbol === "BTC");
  if (!bitcoin) throw new Error("fixture missing");
  render(
    <QueryClientProvider client={new QueryClient()}>
      <OutlookPanel instrument={bitcoin} />
    </QueryClientProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

it("always shows the disclaimer with the lean", async () => {
  show(outlook);
  expect(await screen.findByText("Signals lean up")).toBeInTheDocument();
  expect(screen.getByRole("note")).toHaveTextContent(
    "This is analysis only, not financial advice.",
  );
  expect(screen.getByText("54,567.45")).toBeInTheDocument();
  expect(screen.getByText(/too little price history to check/)).toBeInTheDocument();
});

it("says when there is not enough history", async () => {
  show(null);
  expect(await screen.findByText(/Not enough price history/)).toBeInTheDocument();
});
