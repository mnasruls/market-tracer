import { act, renderHook } from "@testing-library/react";
import { expect, it } from "vitest";
import { parsePins, usePins, useTheme } from "./storage";

it("ignores damaged pin data", () => {
  expect(parsePins(null)).toEqual([]);
  expect(parsePins("not json")).toEqual([]);
  expect(parsePins('{"a":1}')).toEqual([]);
  expect(parsePins('["BTC",3]')).toEqual(["BTC"]);
});

it("remembers pins between visits", () => {
  const first = renderHook(() => usePins());
  act(() => first.result.current[1]("BTC"));
  act(() => first.result.current[1]("XAU"));
  act(() => first.result.current[1]("BTC"));
  const second = renderHook(() => usePins());
  expect(second.result.current[0]).toEqual(["XAU"]);
});

it("switches and saves the theme", () => {
  const { result } = renderHook(() => useTheme());
  expect(result.current[0]).toBe("dark");
  act(() => result.current[1]());
  expect(document.documentElement.dataset.theme).toBe("light");
  expect(localStorage.getItem("theme")).toBe("light");
});
