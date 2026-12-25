# Plan: Market Tracer

A dashboard with no login for tracking stock, crypto, and gold prices. It is for the owner's personal use first; a public release may come later.

**Status:** Phases 1 to 5 are built, except the Finnhub source. Phase 6 is prepared but not deployed.

| Phase | Status |
|---|---|
| 1. Foundation | Done |
| 2. Real-time crypto | Done |
| 3. Stocks and gold | Done with Yahoo. Finnhub for NVDA is postponed. Behavior during a live IDX or Nasdaq session is not yet observed |
| 4. History and charts | Done |
| 5. Interface polish | Done |
| 6. Private VPS deployment | Docker setup, limits, metrics, and backups are ready and tested locally. No server yet |
| 7. Optional | Not started |

## 1. Tracked assets

| Asset | Symbol | Currency | Source | Freshness |
|---|---|---|---|---|
| Bank BRI | BBRI | IDR | Yahoo Finance `BBRI.JK` | Delayed about 10 minutes |
| Bank BCA | BBCA | IDR | Yahoo Finance `BBCA.JK` | Delayed about 10 minutes |
| Bank BNI | BBNI | IDR | Yahoo Finance `BBNI.JK` | Delayed about 10 minutes |
| Bank Mandiri | BMRI | IDR | Yahoo Finance `BMRI.JK` | Delayed about 10 minutes |
| Nvidia | NVDA | USD | Yahoo Finance `NVDA`; Finnhub is planned | Labelled delayed |
| Bitcoin | BTC | USDT | Binance WebSocket | Real time |
| Ethereum | ETH | USDT | Binance WebSocket | Real time |
| Solana | SOL | USDT | Binance WebSocket | Real time |
| Hyperliquid | HYPE | USDT | Binance WebSocket | Real time |
| Gold | XAU | USD/oz, IDR/gram | gold-api.com, exchange rate from Yahoo `IDR=X` | Polled every 30 seconds |

### Results from 26 December 2026

- Lighthouse on mobile: performance 98 and accessibility 100.
- With the backend stopped, the page showed the outage at once and recovered about 3 seconds after a restart.
- A backup was restored into a separate database with matching row counts.

### Source test results (25 December 2026, from the local network)

- `api.binance.com` and `stream.binance.com` are **unreachable**. Use `data-api.binance.vision` (REST) and `data-stream.binance.vision` (WebSocket); both worked, including for HYPE.
- Hyperliquid (`api.hyperliquid.xyz`) worked over REST and WebSocket. It is the crypto fallback.
- Yahoo returned data for all four banks, NVDA, `GC=F`, and `IDR=X`. Five years of daily history and 1-minute intraday data are available for BBRI. `XAUUSD=X` does not exist (404).
- gold-api.com returned the XAU spot price without an API key.
- Finnhub has not been tested because it needs an API key.

### Source risks

- **Yahoo has no official API for this.** The endpoint can change or block us at any time.
- **Licensing is unresolved for public use.** Real-time IDX data is sold under license, and Finnhub's cheaper plans are labelled "Personal Use". Check every source's terms before any public release (Phase 7).
- Each source therefore sits behind an adapter, so it can be replaced without changing the rest of the system.

## 2. Product rules

- Every price shows its **data time**, **source**, and a `Live`, `Delayed`, `Closed`, or `Stale` label. A delayed price is never labelled Live.
- Price changes use different baselines: previous close for stocks, rolling 24 hours for crypto. The UI must say which one applies.
- A fallback source may use a different price basis (spot, perpetual, futures). When the source switches, the label switches too.
- Gold in IDR/gram = XAU ÷ 31.1034768 × USD/IDR. This is a theoretical value, not the Antam retail price.
- The app provides information, not investment advice.

## 3. Architecture

See [ARCHITECTURE.md](ARCHITECTURE.md) for the design, API, and schema.

## 4. Security

The controls in place are listed in [ARCHITECTURE.md](ARCHITECTURE.md#security). While the app is for personal use, the server must not expose it openly; see [DEPLOYMENT.md](DEPLOYMENT.md).

## 5. Interface

- Dark theme by default, with a light option.
- Price cards show a sparkline, the change, a status label, and a subtle flash when the price moves.
- A 24-hour strip shows which markets are open. Assets are grouped: Indonesian banks, crypto, US stocks and gold. Pinned assets come first.
- The detail page has candlesticks, volume, a range picker, and daily statistics.
- Gains and losses use color **and** an icon, so they are readable for color-blind users.
- Responsive from 360 px, with support for keyboards and `prefers-reduced-motion`.
- Loading, disconnected, and stale-data states are each shown.

## 6. Phases

A phase is done only when its criteria are met, tests pass, and the docs are updated.

### Phase 1: Foundation
- **Backend:** Axum skeleton, configuration, logging, Postgres and Redis connections, migrations, seed data for the 10 assets, health checks.
- **Frontend:** Vite skeleton, theme, base layout.
- **Repo:** Docker Compose, CI (format, lint, tests, audit), file length check.
- **Done when:** Postgres, Redis, the backend, and the frontend start with the README commands, and `/health/ready` is green.

### Phase 2: Real-time crypto, from source to screen
- **Backend:** Binance adapter, Hyperliquid fallback, reconnects, Redis, REST quotes, SSE, basic rate limiting.
- **Frontend:** live BTC, ETH, SOL, and HYPE cards, connection indicator.
- **Done when:** prices update without a refresh and recover on their own after the source connection drops.

### Phase 3: Stocks and gold
- **Backend:** Yahoo, Finnhub, and gold-api adapters; USD/IDR rate; IDX and Nasdaq trading hours, including holidays and the IDX midday break.
- **Yahoo polling:** every 30 seconds while the exchange is open, every 15 minutes while closed.
- **Frontend:** all 10 assets, status labels, gold in USD/oz and IDR/gram.
- **Done when:** every asset shows the correct label while its exchange is open, closed, and on holiday.
- **Pitfall:** `chartPreviousClose` with `range=5d` is the close before the 5-day range, not yesterday's close.

### Phase 4: History and charts
- **Backend:** history backfill, 5-minute and daily candles, retention, cached candle endpoint.
- **Frontend:** detail page, candlesticks, volume, range picker, sparklines.
- **Gold:** charts use `GC=F` futures and are labelled as futures, because the price differs from spot.
- **Done when:** all five ranges display for every asset, and the backfill is safe to run repeatedly.

### Phase 5: Interface polish
- Animations, light theme, mobile layout, accessibility, pinned assets in `localStorage`.
- **Done when:** Lighthouse performance and accessibility both score at least 90 on mobile.

### Phase 6: Private VPS deployment
- Deploy with Docker Compose, finish the remaining items in section 4, and set up private access, metrics, and Postgres backups.
- Confirm from the VPS that every data source is reachable, since results may differ from the local network.
- **Done when:** the app works through private access, is unreachable from the open internet, passes a security review with no serious findings, and a backup has been restored successfully.

### Phase 7: Optional
- **Public release:** check every source's terms, replace sources that do not allow it, set up a public domain with HTTPS, and load test SSE.
- **Features:** more assets, asset comparison, browser price alerts, daily summary.

## 7. Decisions

| Topic | Decision |
|---|---|
| IDX prices | A delay of about 10 minutes is acceptable, clearly labelled |
| Audience | The owner only, for now |
| Deployment | VPS with Docker Compose |
| Data sources | Free APIs first, including a free Finnhub key for NVDA |
| Finnhub and VPS | Postponed by the owner. NVDA uses Yahoo, labelled delayed, until then |
| Gold charts | COMEX futures throughout, labelled. Mixing in our own spot prices would show false jumps |
| Gold fallback | None. A futures price in place of spot would look like a price move |
| Intraday candles | 5-minute candles fetched from the sources instead of 1-minute candles built from ticks. Gaps repair themselves |
| SQL checks | Queries are tested against real Postgres instead of checked at compile time, so builds need no database |
| Rate limits | In memory, because there is one backend process |
| Animation | CSS only; no animation library |
| `chrono` | Marked unmaintained in September 2026 (RUSTSEC-2026-0543), with no known vulnerability. Kept because SQLx and `chrono-tz` build on it. Revisit on upgrades |
| Language | Rules, plan, docs, and code comments are in English |
