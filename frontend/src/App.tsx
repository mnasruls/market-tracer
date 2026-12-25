import { useQuery } from "@tanstack/react-query";
import { lazy, Suspense } from "react";
import { Link, Route, Routes } from "react-router";
import { featuresQuery } from "./api/alerts";
import { useConnection } from "./api/quotes";
import { Header } from "./components/Header";
import { AlertsPage } from "./features/alerts/AlertsPage";
import { Dashboard } from "./features/dashboard/Dashboard";
import { PortfolioPage } from "./features/portfolio/PortfolioPage";
import { useTheme } from "./lib/storage";

// The chart library is only needed on this page.
const Detail = lazy(() => import("./features/detail/Detail"));

export function App() {
  const [theme, toggleTheme] = useTheme();
  const connection = useConnection();
  const features = useQuery(featuresQuery);
  const personal = features.data?.personal ?? false;
  return (
    <div className="mx-auto max-w-[1240px] px-4 pb-10 sm:px-6">
      <Header
        theme={theme}
        onToggleTheme={toggleTheme}
        connection={connection}
        showPersonal={personal}
      />
      {connection === "lost" && (
        <p
          role="alert"
          className="mb-5 rounded-lg border border-down/50 bg-down/10 px-4 py-3"
        >
          Connection lost. Prices are paused until it returns.
        </p>
      )}
      <main>
        <Suspense fallback={<div className="min-h-[70vh]" />}>
          <Routes>
            <Route index element={<Dashboard />} />
            <Route path="asset/:symbol" element={<Detail theme={theme} />} />
            {personal && <Route path="alerts" element={<AlertsPage />} />}
            {personal && <Route path="portfolio" element={<PortfolioPage />} />}
            <Route path="*" element={features.isPending ? null : <NotFound />} />
          </Routes>
        </Suspense>
      </main>
      <footer className="mt-12 border-t border-line pt-5 text-sm text-muted">
        Times are in your local time zone. Prices can be delayed and are not investment
        advice.
      </footer>
    </div>
  );
}

function NotFound() {
  return (
    <div className="py-20 text-center">
      <h1 className="text-2xl font-semibold">This page does not exist</h1>
      <Link to="/" className="mt-3 inline-block text-gold underline">
        Back to all prices
      </Link>
    </div>
  );
}
