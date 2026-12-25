import type { Candle, Story } from "../../api/types";

const HOUR = 3_600;
const DAY = 86_400;
/** Long enough for a weekend, after which old candles say nothing about news. */
const LONGEST_CLOSURE = 5 * DAY;

export interface NewsGroup {
  /** The candle that carries the dot. */
  time: number;
  /** Newest first. */
  stories: Story[];
}

/**
 * Groups stories into one dot per hour, day, or candle, whichever suits the
 * chart, so that dots stay apart. Each dot sits on the last candle that had
 * begun when its first story was published.
 */
export function groupNews(
  candles: Pick<Candle, "time">[],
  intervalSeconds: number,
  stories: Story[],
): NewsGroup[] {
  const last = candles.at(-1);
  if (!last) return [];
  // On a one-day chart, news from after the session would pile up at its end.
  const tail = intervalSeconds < 1800 ? HOUR : LONGEST_CLOSURE;
  const groups = new Map<number, NewsGroup>();
  const oldestFirst = stories
    .map((story) => ({ story, time: Date.parse(story.published_at) / 1000 }))
    .sort((a, b) => a.time - b.time);
  let position = -1;
  for (const { story, time } of oldestFirst) {
    while ((candles[position + 1]?.time ?? Infinity) <= time) position++;
    const candle = candles[position];
    if (!candle || time > last.time + Math.max(tail, intervalSeconds)) continue;
    const key = groupKey(candle.time, intervalSeconds);
    const group = groups.get(key);
    if (group) group.stories.unshift(story);
    else groups.set(key, { time: candle.time, stories: [story] });
  }
  return [...groups.values()];
}

function groupKey(time: number, intervalSeconds: number): number {
  if (intervalSeconds >= DAY) return time;
  if (intervalSeconds < 1800) return Math.floor(time / HOUR);
  // Days follow the viewer's calendar, like the times on the chart.
  return new Date(time * 1000).setHours(0, 0, 0, 0);
}
