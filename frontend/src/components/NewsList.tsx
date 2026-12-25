import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { newsQuery, type NewsFilter } from "../api/client";
import type { Story } from "../api/types";
import { formatAge, TOPIC_LABEL } from "../lib/format";
import { useNow } from "../lib/useNow";
import { LoadError } from "./LoadError";

/** Recent headlines on topics that tend to move prices. */
export function NewsList({ filter }: { filter: NewsFilter }) {
  const query = useQuery({ ...newsQuery(filter), placeholderData: keepPreviousData });
  const now = useNow(60_000);
  if (query.isPending) {
    return (
      <div
        role="status"
        aria-label="Loading news"
        className="h-64 rounded-xl bg-surface"
      />
    );
  }
  if (query.isError) {
    return <LoadError what="the news" onRetry={() => void query.refetch()} />;
  }
  if (query.data.length === 0) {
    return (
      <p className="rounded-xl border border-line bg-surface p-8 text-center text-muted">
        No price-moving news found recently
      </p>
    );
  }
  return (
    <>
      <ul
        className={`grid gap-x-8 rounded-xl border border-line bg-surface px-4 transition-opacity sm:px-5 lg:grid-cols-2 ${query.isPlaceholderData ? "opacity-50" : ""}`}
      >
        {query.data.map((story) => (
          <StoryItem key={story.url} story={story} now={now} />
        ))}
      </ul>
      <p className="mt-2 text-sm text-muted">
        Headlines are picked by keyword from Google News and are not checked for accuracy.
      </p>
    </>
  );
}

export function StoryItem({ story, now }: { story: Story; now: Date }) {
  return (
    <li className="border-b border-line py-3.5 last:border-b-0 lg:odd:nth-last-2:border-b-0">
      <a
        href={story.url}
        target="_blank"
        rel="noopener noreferrer"
        className="font-medium hover:text-gold"
      >
        {story.title}
        <span className="sr-only"> (opens in a new tab)</span>
      </a>
      <p className="mt-1.5 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-xs text-muted">
        {story.topics.map((topic) => (
          <span
            key={topic}
            className="rounded-full border border-gold/50 px-2 py-0.5 text-ink"
          >
            {TOPIC_LABEL[topic]}
          </span>
        ))}
        <span className="font-medium text-ink">{story.symbols.join(", ")}</span>
        <span>{story.publisher}</span>
        <time dateTime={story.published_at}>{formatAge(story.published_at, now)}</time>
      </p>
    </li>
  );
}
