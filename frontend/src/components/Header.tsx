import { Link, NavLink } from "react-router";
import type { Connection } from "../api/quoteStore";
import type { Theme } from "../lib/storage";

interface Props {
  theme: Theme;
  onToggleTheme: () => void;
  connection: Connection;
  showPersonal: boolean;
}

const CONNECTION: Record<Connection, { label: string; dot: string }> = {
  connecting: { label: "Connecting", dot: "bg-muted" },
  open: { label: "Connected", dot: "bg-up" },
  lost: { label: "Reconnecting", dot: "bg-down" },
};

const navLink = ({ isActive }: { isActive: boolean }) =>
  isActive ? "text-gold" : "hover:text-gold";

export function Header({ theme, onToggleTheme, connection, showPersonal }: Props) {
  const { label, dot } = CONNECTION[connection];
  return (
    <header className="flex items-center gap-3 py-5 sm:gap-4">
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
        <span className={showPersonal ? "max-sm:sr-only" : ""}>Market Tracer</span>
      </Link>
      <nav aria-label="Pages" className="flex gap-3 text-sm font-medium sm:gap-4">
        <NavLink to="/compare" className={navLink}>
          Compare
        </NavLink>
        {showPersonal && (
          <>
            <NavLink to="/portfolio" className={navLink}>
              Portfolio
            </NavLink>
            <NavLink to="/alerts" className={navLink}>
              Alerts
            </NavLink>
          </>
        )}
      </nav>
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
