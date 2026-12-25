import type { Candle } from "../../api/types";

export interface CompareInput {
  symbol: string;
  candles: Pick<Candle, "time" | "close">[];
}

export interface CompareRow {
  time: number;
  /** Per asset, in input order: change since the start, and the price used. */
  values: { pct: number; close: string }[];
}

export interface Comparison {
  rows: CompareRow[];
  /** The asset whose history begins well after the others, if any. */
  limitedBy: string | null;
}

/** Assets rarely start at the same minute. Only a real gap is worth a note. */
const NOTABLE_GAP = 14 * 86_400;

/**
 * Percentage change of several assets from one shared starting point.
 *
 * Markets trade at different times, so each asset keeps its last known close
 * until its next one. The start is the first moment every asset has a price.
 */
export function compareSeries(inputs: CompareInput[]): Comparison {
  const firsts = inputs.map(({ candles }) => candles[0]?.time);
  if (firsts.length === 0 || firsts.includes(undefined)) {
    return { rows: [], limitedBy: null };
  }
  const starts = firsts as number[];
  const start = Math.max(...starts);
  const late = start - Math.min(...starts) > NOTABLE_GAP;
  const times = new Set(
    inputs.flatMap(({ candles }) =>
      candles.map(({ time }) => time).filter((time) => time >= start),
    ),
  );
  const next = inputs.map(() => 0);
  const latest = inputs.map(() => "");
  const base = inputs.map(() => 0);
  const rows = [...times]
    .sort((a, b) => a - b)
    .map((time) => ({
      time,
      values: inputs.map(({ candles }, index) => {
        let position = next[index] ?? 0;
        for (; (candles[position]?.time ?? Infinity) <= time; position++) {
          latest[index] = candles[position]?.close ?? "";
        }
        next[index] = position;
        const close = latest[index] ?? "";
        base[index] ||= Number(close);
        return { pct: (Number(close) / (base[index] ?? 1) - 1) * 100, close };
      }),
    }));
  return {
    rows,
    limitedBy: late ? (inputs[starts.indexOf(start)]?.symbol ?? null) : null,
  };
}
