import { StoryItem } from "../../components/NewsList";
import { useNow } from "../../lib/useNow";
import { formatCandleTime } from "./chartTime";
import type { NewsGroup } from "./newsMarks";

const BUTTON =
  "min-h-9 rounded-lg border border-line px-3 text-sm font-medium hover:bg-raised disabled:cursor-not-allowed disabled:opacity-40";

/** The stories behind the chart's dots, reachable without touching the chart. */
export function ChartNews(props: {
  groups: NewsGroup[];
  loading: boolean;
  intervalSeconds: number;
  shown: boolean;
  onToggle: () => void;
  selected: number | null;
  onSelect: (time: number | null) => void;
}) {
  const { groups, loading, intervalSeconds, shown, onToggle, selected, onSelect } = props;
  const now = useNow(60_000);
  const index = groups.findIndex((group) => group.time === selected);
  const group = groups[index];
  const go = (to: number) => onSelect(groups[to]?.time ?? null);
  return (
    <div className="mt-3 border-t border-line pt-3">
      <div className="flex flex-wrap items-center gap-2">
        <button type="button" aria-pressed={shown} onClick={onToggle} className={BUTTON}>
          {shown ? "Hide news dots" : "Show news dots"}
        </button>
        {shown && groups.length > 0 && (
          <>
            <button
              type="button"
              className={BUTTON}
              disabled={index === 0}
              // Starts from the newest, which is usually the most relevant.
              onClick={() => go(index < 0 ? groups.length - 1 : index - 1)}
            >
              {index < 0 ? "Read the latest" : "Earlier news"}
            </button>
            {group && (
              <>
                <button
                  type="button"
                  className={BUTTON}
                  disabled={index === groups.length - 1}
                  onClick={() => go(index + 1)}
                >
                  Later news
                </button>
                <button type="button" className={BUTTON} onClick={() => onSelect(null)}>
                  Close
                </button>
              </>
            )}
          </>
        )}
        {shown && (
          <p className="text-sm text-muted">
            {loading
              ? "Loading news"
              : groups.length === 0
                ? "No stored news in this period."
                : !group && "Select a dot to read its headlines."}
          </p>
        )}
      </div>
      {shown && group && (
        <section
          aria-label="News at the selected dot"
          aria-live="polite"
          className="mt-3"
        >
          <h3 className="text-sm font-medium">
            Published around {formatCandleTime(group.time, intervalSeconds)}
          </h3>
          <ul className="max-h-72 overflow-y-auto" tabIndex={0}>
            {group.stories.map((story) => (
              <StoryItem key={story.url} story={story} now={now} />
            ))}
          </ul>
        </section>
      )}
      {shown && (
        <p className="mt-2 text-xs text-muted">
          Dots show when news came out, not that it moved the price. News is kept for 60
          days, so older parts of a chart have none.
        </p>
      )}
    </div>
  );
}
