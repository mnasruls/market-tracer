import { expect, it } from "vitest";
import type { Lean, Outlook } from "../../api/types";
import { describeTrackRecord, summarize } from "./outlookText";

function outlook(lean: Lean, rose: number, usual = 50): Outlook {
  const signal = (vote: Lean) => ({ name: vote, vote, reason: "" });
  return {
    lean,
    horizon_days: 5,
    as_of: "2026-12-24T00:00:00Z",
    close: "100",
    signals: [signal("up"), signal("up"), signal("down"), signal("mixed")],
    range_low: "90",
    range_high: "110",
    support: "85",
    resistance: "105",
    track_record: {
      cases: 1437,
      rose_pct: rose,
      usual_rose_pct: usual,
      range_held_pct: 71.3,
    },
  };
}

const verdict = (lean: Lean, rose: number) =>
  describeTrackRecord(outlook(lean, rose), "days")[0];

it("summarizes votes", () => {
  expect(summarize(outlook("up", 50))).toEqual({
    headline: "Signals lean up",
    detail: "2 up, 1 down, 1 neutral",
  });
  expect(summarize(outlook("mixed", 50)).headline).toBe("Signals are mixed");
});

it("admits when signals did no better than chance", () => {
  expect(verdict("down", 51.7)).toContain("not a forecast");
  expect(verdict("down", 51.7)).toContain("On 1,437 past days when signals leaned down");
});

it("compares the result with the direction of the lean", () => {
  expect(verdict("up", 58)).toContain("better than chance");
  expect(verdict("down", 42)).toContain("better than chance");
  expect(verdict("down", 58)).toContain("went against the signals");
  expect(verdict("mixed", 58)).toContain("no direction");
});
