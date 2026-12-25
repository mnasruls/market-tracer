import type { Outlook } from "../../api/types";

/** A smaller gap than this is within what chance would produce. */
const MEANINGFUL_GAP = 5;

export function summarize({ lean, signals }: Outlook): {
  headline: string;
  detail: string;
} {
  const count = (vote: string) => signals.filter((signal) => signal.vote === vote).length;
  const [up, down] = [count("up"), count("down")];
  const headline =
    lean === "mixed"
      ? "Signals are mixed"
      : `Signals lean ${lean === "up" ? "up" : "down"}`;
  const neutral = signals.length - up - down;
  return { headline, detail: `${up} up, ${down} down, ${neutral} neutral` };
}

/** Says plainly whether the signals have been any better than chance. */
export function describeTrackRecord(outlook: Outlook, days: string): string[] {
  const record = outlook.track_record;
  if (!record) return [];
  const state = outlook.lean === "mixed" ? "were mixed" : `leaned ${outlook.lean}`;
  const gap = record.rose_pct - record.usual_rose_pct;
  const agrees = outlook.lean === "up" ? gap > 0 : gap < 0;
  let verdict: string;
  if (Math.abs(gap) < MEANINGFUL_GAP) {
    verdict =
      "That is about the same, so read the signals as a description of the trend, not a forecast.";
  } else if (outlook.lean === "mixed") {
    verdict = "Mixed signals still give no direction to rely on.";
  } else if (agrees) {
    verdict = "The signals did better than chance here, which may not continue.";
  } else {
    verdict =
      "The price more often went against the signals, so be careful with them here.";
  }
  return [
    `On ${record.cases.toLocaleString("en-US")} past days when signals ${state}, the price was higher ${outlook.horizon_days} ${days} later ${record.rose_pct}% of the time. Across all days it was ${record.usual_rose_pct}%. ${verdict}`,
    `The price ended inside the typical range ${record.range_held_pct}% of the time.`,
  ];
}
