import { describe, expect, it } from "vitest";
import {
  direction,
  formatAge,
  formatAsOf,
  formatCompact,
  formatPrice,
  formatSigned,
  formatUpcoming,
} from "./format";

describe("numbers", () => {
  it("formats prices per currency", () => {
    expect(formatPrice("2990", "IDR", 0)).toBe("Rp2,990");
    expect(formatPrice("141.8", "USD", 2)).toBe("$141.80");
    expect(formatPrice("49511.94", "USDT", 2)).toBe("49,511.94");
  });

  it("keeps digits a float would lose", () => {
    expect(formatPrice("9007199254740993.25", "USD", 2)).toBe(
      "$9,007,199,254,740,993.25",
    );
  });

  it("always shows the sign of a change", () => {
    expect(formatSigned("0.673", 2)).toBe("+0.67");
    expect(formatSigned("-0.475", 2)).toMatch(/^-0\.4[78]$/);
    expect(formatSigned("0", 2)).toBe("0.00");
  });

  it("shortens volumes", () => {
    expect(formatCompact("143867200")).toBe("143.87M");
  });

  it("reads direction from a change", () => {
    expect(["1", "-1", "0", null].map(direction)).toEqual(["up", "down", "flat", "flat"]);
  });
});

describe("times in Jakarta", () => {
  const now = new Date("2026-12-26T03:00:00Z");

  it("adds the date only when it is not today", () => {
    expect(formatAsOf("2026-12-26T02:30:05Z", now)).toBe("09:30");
    expect(formatAsOf("2026-12-26T02:30:05Z", now, true)).toBe("09:30:05");
    expect(formatAsOf("2026-12-23T09:14:00Z", now)).toMatch(/^23 Dec,? 16:14$/);
  });

  it("describes how old a story is", () => {
    expect(formatAge("2026-12-26T02:15:00Z", now)).toBe("45 min ago");
    expect(formatAge("2026-12-25T21:00:00Z", now)).toBe("6 h ago");
    expect(formatAge("2026-12-25T02:00:00Z", now)).toBe("1 day ago");
    expect(formatAge("2026-12-20T02:00:00Z", now)).toBe("6 days ago");
  });

  it("names the weekday of an upcoming opening", () => {
    expect(formatUpcoming("2026-12-28T02:00:00Z", now)).toMatch(/^Mon,? 09:00$/);
    expect(formatUpcoming("2026-12-26T09:00:00Z", now)).toBe("16:00");
  });
});
