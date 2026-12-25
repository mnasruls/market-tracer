import { useState } from "react";

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Storage can be blocked or full. The choice then lasts for this visit.
  }
}

export type Theme = "dark" | "light";

export function useTheme(): [Theme, () => void] {
  const [theme, setTheme] = useState<Theme>(() =>
    document.documentElement.dataset.theme === "light" ? "light" : "dark",
  );
  const toggle = () => {
    const next = theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = next;
    write("theme", next);
    setTheme(next);
  };
  return [theme, toggle];
}

export function parsePins(raw: string | null): string[] {
  try {
    const value: unknown = JSON.parse(raw ?? "[]");
    return Array.isArray(value) ? value.filter((item) => typeof item === "string") : [];
  } catch {
    return [];
  }
}

export function usePins(): [string[], (symbol: string) => void] {
  const [pins, setPins] = useState(() => parsePins(read("pins")));
  const toggle = (symbol: string) => {
    const next = pins.includes(symbol)
      ? pins.filter((pin) => pin !== symbol)
      : [...pins, symbol];
    write("pins", JSON.stringify(next));
    setPins(next);
  };
  return [pins, toggle];
}

/** Whether money amounts are hidden, for example when others can see the screen. */
export function useHiddenAmounts(): [boolean, () => void] {
  const [hidden, setHidden] = useState(() => read("hide-amounts") === "true");
  const toggle = () => {
    write("hide-amounts", String(!hidden));
    setHidden(!hidden);
  };
  return [hidden, toggle];
}
