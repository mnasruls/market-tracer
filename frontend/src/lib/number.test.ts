import { expect, it } from "vitest";
import { parseNumber, parsePositive } from "./number";

it("reads Indonesian and English thousands for whole amounts", () => {
  for (const text of ["1.250.000", "1,250,000", " 1250000 "]) {
    expect(parseNumber(text, true), text).toBe("1250000");
  }
});

it("reads decimals elsewhere", () => {
  expect(parseNumber("50,000.25", false)).toBe("50000.25");
  expect(parseNumber("0.005", false)).toBe("0.005");
});

it("refuses anything that could be misread", () => {
  for (const text of ["2900.50", "0.500", "1.25", "12.3456"]) {
    expect(parseNumber(text, true), text).toBeNull();
  }
  for (const text of ["0,5", "0,500", "2,5", "1.2.3", "1e5", "-1", ""]) {
    expect(parseNumber(text, false), text).toBeNull();
  }
});

it("can require more than zero", () => {
  expect(parseNumber("0", true)).toBe("0");
  expect(parsePositive("0", true)).toBeNull();
  expect(parsePositive("0.00", false)).toBeNull();
});
