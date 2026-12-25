import { render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { expect, it } from "vitest";
import type { Summary, SummaryAsset } from "../../api/summary";
import { instruments } from "../../test/fixtures";
import { MorningBrief } from "./MorningBrief";

const asset = (symbol: string, change: string): SummaryAsset => ({
  symbol,
  name: symbol,
  date: "2026-12-25",
  close: "49949.27",
  change_pct: change,
  price_basis: symbol === "XAU" ? "futures" : "spot",
  note: null,
});
const summary: Summary = {
  day: "2026-12-26",
  created_at: "2026-12-26T00:16:00Z",
  overview: { text: "Fund flows lead the news.", sources: [] },
  assets: [
    {
      ...asset("BTC", "-1.25"),
      note: {
        text: "Outflows may have weighed on it. <b>Bold</b>",
        sources: [
          {
            title: "Funds see outflows",
            publisher: "Example",
            url: "https://n.example/1",
          },
        ],
      },
    },
    asset("XAU", "0.40"),
  ],
  coming_up: {
    text: "Rates matter for banks.",
    sources: [
      { title: "Bank Indonesia, Wed 20 Jan", publisher: "Bank Indonesia", url: null },
    ],
  },
};

function show() {
  render(
    <MemoryRouter>
      <MorningBrief
        summary={summary}
        instruments={instruments}
        now={new Date("2026-12-26T02:00:00Z")}
      />
    </MemoryRouter>,
  );
}

it("shows our numbers next to the text and links its sources", () => {
  show();
  const item = screen.getByRole("link", { name: "BTC" }).closest("li") as HTMLElement;
  expect(within(item).getByText(/-1\.25%/)).toBeInTheDocument();
  expect(within(item).getByText(/to 49,949\.27 on Fri,? 25 Dec/)).toBeInTheDocument();
  const source = within(item).getByRole("link", { name: /Funds see outflows/ });
  expect(source).toHaveAttribute("href", "https://n.example/1");
  expect(source).toHaveAttribute("rel", "noopener noreferrer");
  expect(screen.getByText("Bank Indonesia, Wed 20 Jan")).toBeInTheDocument();
});

it("shows the model's text as plain text", () => {
  show();
  expect(screen.getByText(/<b>Bold<\/b>/)).toBeInTheDocument();
});

it("says when no headline explains a move, and that it is not advice", () => {
  show();
  const list = screen.getByText("No headline to explain the move")
    .nextElementSibling as HTMLElement;
  expect(within(list).getByRole("link", { name: "XAU" })).toBeInTheDocument();
  expect(within(list).getByText(/COMEX futures/)).toBeInTheDocument();
  expect(screen.getByRole("note")).toHaveTextContent(
    "This is analysis only, not financial advice.",
  );
  expect(screen.getByText(/written by AI at/)).toHaveTextContent("07:16");
});
