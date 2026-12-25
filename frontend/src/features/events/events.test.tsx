import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";
import type { Calendar, MarketEvent } from "../../api/events";
import type { Instrument } from "../../api/types";
import { instruments } from "../../test/fixtures";
import { dividendsByCandle } from "../detail/dividendMarks";
import { ComingUp } from "./ComingUp";
import { formatDistance, formatWhen } from "./eventText";

const bbri = instruments[0] as Instrument;

function make(changes: Partial<MarketEvent>): MarketEvent {
  return {
    id: 1,
    kind: "dividend",
    symbol: "BBRI",
    date: "2027-01-04",
    at: null,
    amount: "140",
    last_day_to_buy: "2026-12-30",
    confirmed: true,
    source: "Example",
    url: null,
    own: false,
    ...changes,
  };
}
const fed = make({
  id: 2,
  kind: "fed",
  symbol: null,
  date: "2027-01-27",
  at: "2027-01-27T19:00:00Z",
  amount: null,
  last_day_to_buy: null,
  url: "https://fed.example",
});

const requests: { method: string; body: unknown }[] = [];
afterEach(() => vi.unstubAllGlobals());

function show(calendar: Partial<Calendar>, props = {}) {
  requests.length = 0;
  const body = { upcoming: [], past_dividends: [], missing: [], ...calendar };
  vi.stubGlobal(
    "fetch",
    vi.fn((_: string, init: RequestInit = {}) => {
      requests.push({ method: init.method ?? "GET", body: init.body });
      const status = init.method === "POST" ? 201 : 200;
      return Promise.resolve(new Response(JSON.stringify(body), { status }));
    }),
  );
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <ComingUp instruments={instruments} {...props} />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

it("shows what, when, and the source", async () => {
  show({ upcoming: [make({}), fed] });
  const [dividend, decision] = await screen.findAllByRole("listitem");
  const first = within(dividend as HTMLElement);
  expect(first.getByText(/^Mon,? 4 Jan$/)).toBeInTheDocument();
  expect(first.getByText("Rp140 a share")).toBeInTheDocument();
  expect(
    first.getByText(/^Last trading day that includes it: Wed,? 30 Dec$/),
  ).toBeInTheDocument();
  const second = within(decision as HTMLElement);
  expect(second.getByText(/^Thu,? 28 Jan,? 02:00$/)).toBeInTheDocument();
  expect(second.getByRole("link", { name: "Example" })).toHaveAttribute(
    "rel",
    "noopener noreferrer",
  );
});

it("labels estimates and warns about missing years", async () => {
  show({
    upcoming: [make({ kind: "earnings", confirmed: false, amount: null })],
    missing: [{ kind: "bank_indonesia", year: 2028 }],
  });
  expect(await screen.findByText(/Estimated date/)).toBeInTheDocument();
  expect(screen.getByText(/missing.*Bank Indonesia 2028/)).toBeInTheDocument();
});

it("counts days by the viewer's calendar", () => {
  // The tests run in Jakarta, where this is 23:00 on 27 January.
  const now = new Date("2027-01-27T16:00:00Z");
  expect(formatDistance(fed, now)).toBe("Tomorrow");
  expect(formatDistance(make({ date: "2027-01-27" }), now)).toBe("Today");
  expect(formatDistance(make({ date: "2027-02-01" }), now)).toBe("In 5 days");
  expect(formatWhen(make({ date: "2027-01-04" }))).toMatch(/^Mon,? 4 Jan$/);
});

it("lets the owner add a dividend for a stock only", async () => {
  show({}, { asset: bbri, canAdd: true });
  await userEvent.click(await screen.findByText("Add a date"));
  await userEvent.type(screen.getByLabelText("Ex-date"), "2099-01-05");
  await userEvent.type(screen.getByLabelText(/^Amount a share/), "208.4");
  await userEvent.click(screen.getByRole("button", { name: "Add date" }));
  expect(await screen.findByText("Date added.")).toBeInTheDocument();
  const sent = requests.find((request) => request.method === "POST")?.body as string;
  expect(JSON.parse(sent)).toEqual({
    kind: "dividend",
    symbol: "BBRI",
    date: "2099-01-05",
    amount: "208.4",
  });
});

it("offers no form for crypto or without personal features", async () => {
  show({}, { asset: instruments[1], canAdd: true });
  await screen.findByText(/No known dates/);
  expect(screen.queryByText("Add a date")).not.toBeInTheDocument();
});

it("finds the candle of each dividend", () => {
  const candle = (time: string) => ({
    time: Date.parse(time) / 1000,
    open: "1",
    high: "1",
    low: "1",
    close: "1",
    volume: "1",
  });
  const paid = [make({ date: "2026-12-30" })];
  const times = (list: string[], interval: number) =>
    [...dividendsByCandle(list.map(candle), interval, paid).keys()].map((time) =>
      new Date(time * 1000).toISOString(),
    );
  const week = ["2026-12-21T00:00:00Z", "2026-12-28T00:00:00Z"];
  expect(times(week, 7 * 86_400)).toEqual(["2026-12-28T00:00:00.000Z"]);
  const hours = ["2026-12-29T08:00:00Z", "2026-12-30T02:00:00Z", "2026-12-30T03:00:00Z"];
  expect(times(hours, 1800)).toEqual(["2026-12-30T02:00:00.000Z"]);
  expect(times(["2026-12-31T00:00:00Z"], 86_400)).toEqual([]);
});
