import { expect, it } from "vitest";
import { sparkPoints } from "./Sparkline";

it("puts the highest value at the top and spans the width", () => {
  const points = sparkPoints([1, 3, 2]);
  expect(points[0]).toEqual([4, 44]);
  expect(points[1]?.[1]).toBe(4);
  expect(points[2]?.[0]).toBe(196);
});

it("draws unchanged prices as a level line", () => {
  expect(sparkPoints([5, 5]).map(([, y]) => y)).toEqual([24, 24]);
});
