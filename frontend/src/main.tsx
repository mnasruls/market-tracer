import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter } from "react-router";
import { App } from "./App";
import { API_BASE } from "./api/client";
import { QuoteStore } from "./api/quoteStore";
import { QuotesProvider } from "./api/quotes";
import "./index.css";

const queryClient = new QueryClient();
const store = new QuoteStore(() => new EventSource(`${API_BASE}/stream`));

const root = document.getElementById("root");
if (!root) throw new Error("Missing #root element");

createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <QuotesProvider store={store}>
        <BrowserRouter>
          <App />
        </BrowserRouter>
      </QuotesProvider>
    </QueryClientProvider>
  </StrictMode>,
);
