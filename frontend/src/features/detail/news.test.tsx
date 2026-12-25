import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { expect, it } from "vitest";
import type { Story } from "../../api/types";
import { ChartNews } from "./ChartNews";
import { groupNews } from "./newsMarks";

const story = (published_at: string): Story => ({
  title: `Story at ${published_at}`,
  url: `https://news.example/${published_at}`,
  publisher: "Example",
  topics: ["rates"],
  symbols: ["BTC"],
  published_at,
});
const candle = (time: string) => ({ time: Date.parse(time) / 1000 });
const group = (candles: string[], interval: number, stories: string[]) =>
  groupNews(candles.map(candle), interval, stories.map(story)).map(
    ({ time, stories }) => [
      new Date(time * 1000).toISOString().slice(0, 16),
      stories.length,
    ],
  );

it("puts a story on the candle that was forming", () => {
  const days = ["2026-12-23T00:00Z", "2026-12-24T00:00Z", "2026-12-25T00:00Z"];
  expect(
    group(days, 86_400, [
      "2026-12-24T23:59:00Z",
      "2026-12-24T01:00:00Z",
      "2026-12-20T01:00:00Z",
    ]),
  ).toEqual([["2026-12-24T00:00", 2]]);
});

it("shows one dot per local day on week and month charts", () => {
  // Midnight in Jakarta, where the tests run, is 17:00 UTC.
  const hours = ["2026-12-24T10:00Z", "2026-12-24T16:00Z", "2026-12-24T17:00Z"];
  expect(
    group(hours, 3600, [
      "2026-12-24T10:30:00Z",
      "2026-12-24T16:30:00Z",
      "2026-12-24T17:30:00Z",
    ]),
  ).toEqual([
    ["2026-12-24T10:00", 2],
    ["2026-12-24T17:00", 1],
  ]);
});

it("keeps weekend news on longer charts but not on a one-day chart", () => {
  const friday = ["2026-12-18T08:55Z"];
  const sunday = ["2026-12-20T03:00:00Z"];
  expect(group(friday, 3600, sunday)).toHaveLength(1);
  expect(group(friday, 300, sunday)).toHaveLength(0);
  expect(group(friday, 3600, ["2026-12-26T03:00:00Z"])).toHaveLength(0);
  expect(group([], 300, sunday)).toEqual([]);
});

it("opens every dot with buttons alone", async () => {
  const groups = groupNews(
    ["2026-12-23T00:00Z", "2026-12-24T00:00Z"].map(candle),
    86_400,
    [story("2026-12-23T05:00:00Z"), story("2026-12-24T05:00:00Z")],
  );
  function Harness() {
    const [selected, setSelected] = useState<number | null>(null);
    return (
      <ChartNews
        groups={groups}
        loading={false}
        intervalSeconds={86_400}
        shown
        onToggle={() => {}}
        selected={selected}
        onSelect={setSelected}
      />
    );
  }
  render(<Harness />);
  await userEvent.click(screen.getByRole("button", { name: "Read the latest" }));
  expect(screen.getByText("Published around 24 Dec 2026")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Later news" })).toBeDisabled();
  await userEvent.click(screen.getByRole("button", { name: "Earlier news" }));
  expect(screen.getByRole("link", { name: /Story at 2026-12-23/ })).toBeInTheDocument();
  expect(screen.getByText(/not that it moved the price/)).toBeInTheDocument();
});
