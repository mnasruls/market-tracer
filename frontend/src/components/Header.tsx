import { Link } from "react-router";
import type { Connection } from "../api/quoteStore";
import type { Theme } from "../lib/storage";

interface Props {
  theme: Theme;
  onToggleTheme: () => void;
  connection: Connection;
  showAlerts: boolean;
}

const CONNECTION: Record<Connection, { label: string; dot: string }> = {
  connecting: { label: "Connecting", dot: "bg-muted" },
  open: { label: "Connected", dot: "bg-up" },
  lost: { label: "Reconnecting", dot: "bg-down" },
};

export function Header({ theme, onToggleTheme, connection, showAlerts }: Props) {
  const { label, dot } = CONNECTION[connection];
  return (
    <header className="flex items-center gap-4 py-5">
      <Link to="/" className="mr-auto flex items-center gap-2.5 text-lg font-bold">
        <svg viewBox="0 0 32 24" className="h-5 text-gold" aria-hidden="true">
          <path
            d="M2 19l8-9 6 5L28 4"
            fill="none"
            stroke="currentColor"
            strokeWidth="3.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
        Market Tracer
      </Link>
      {showAlerts && (
        <Link to="/alerts" className="text-sm font-medium hover:text-gold">
          Alerts
        </Link>
      )}
      <span role="status" className="flex items-center gap-2 text-sm text-muted">
        <span className={`size-2 rounded-full ${dot}`} aria-hidden="true" />
        <span className="max-sm:sr-only">{label}</span>
      </span>
      <button
        type="button"
        onClick={onToggleTheme}
        className="grid size-10 place-items-center rounded-lg border border-line hover:bg-raised"
        aria-label={theme === "dark" ? "Use light theme" : "Use dark theme"}
      >
        <svg viewBox="0 0 20 20" className="size-[18px]" aria-hidden="true">
          <circle
            cx="10"
            cy="10"
            r="7.25"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
          />
          <path d="M10 2.75a7.25 7.25 0 0 1 0 14.5z" fill="currentColor" />
        </svg>
      </button>
    </header>
  );
}
