import { useState } from "react";
import { formatPrice } from "../lib/format";

interface Props {
  value: string;
  currency: string;
  decimals: number;
  className?: string;
}

/** A price that flashes briefly when it moves. */
export function Price({ value, currency, decimals, className = "" }: Props) {
  const [shown, setShown] = useState({ value, tick: 0, moved: "" });
  if (shown.value !== value) {
    const moved = Number(value) > Number(shown.value) ? "tick-up" : "tick-down";
    setShown({ value, tick: shown.tick + 1, moved });
  }
  return (
    // A new key restarts the animation on every move.
    <span
      key={shown.tick}
      className={`figures -mx-1 rounded px-1 ${shown.moved} ${className}`}
    >
      {formatPrice(value, currency, decimals)}
    </span>
  );
}
