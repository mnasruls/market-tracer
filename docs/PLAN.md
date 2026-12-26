# Plan: Market Tracer

A dashboard with no login for tracking stock, crypto, and gold prices. It is for the owner's personal use first; a public release may come later.

**Status:** Phases 1 to 5 and 8 to 14 are built, except the Finnhub source. Phase 6 is prepared but not deployed.

| Phase | Status |
|---|---|
| 1. Foundation | Done |
| 2. Real-time crypto | Done |
| 3. Stocks and gold | Done with Yahoo. Finnhub for NVDA is postponed. Behavior during a live IDX or Nasdaq session is not yet observed |
| 4. History and charts | Done |
| 5. Interface polish | Done |
| 6. Private VPS deployment | Docker setup, limits, metrics, and backups are ready and tested locally. No server yet |
| 7. Optional | Not started |
| 8. Outlook and news | Done |
| 9. Price alerts by Telegram | Built. Sending a real Telegram message is not yet verified, because it needs the owner's bot token |
| 10. Portfolio | Done |
| 11. Event calendar | Done. NVDA's next earnings date is an estimate until Nvidia announces it |
| 12. Chart comparison and news markers | Done. An "in Rupiah" option for the comparison is not built |
| 13. Daily AI summary | Built and tested against a mock. No real summary yet, because it needs the owner's API key. The week of reading is still open |
| 14. Custom watchlist | Done. An added stock during a live session is not yet observed |
| 15. Portfolio history | Proposed, not started |

## 1. Tracked assets

The starting list. The owner can add more since Phase 14.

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
- **Personal features:** alerts and the portfolio must stay switched off on a public site, because there is no login.

### Phase 8: Outlook and news
- **Outlook:** seven common technical indicators vote on a direction, with a typical 5-day price range, support, and resistance.
- **News:** headlines per asset and per asset class, tagged by topic, such as quantum computing for Bitcoin.
- **Done when:** every asset shows both, the disclaimer always appears with the outlook, and the outlook shows how it did in the past.

### Phase 9: Price alerts by Telegram

A message arrives when a price crosses a level or moves by a set percentage, without the page being open.

- **Rules:** price above, price below, or a move of X% against the asset's usual baseline. An optional note is included in the message.
- **Backend:** `alerts` and `alert_events` tables, a job that checks each quote from the hub, a Telegram sender with retries, and endpoints to list, create, pause, and delete alerts.
- **Frontend:** an "Alert me" form on each asset page, and a page listing active and past alerts.
- **Correctness:**
  - An alert fires once, then waits until the price moves back by a margin, so a price hovering at the level does not send a stream of messages.
  - State is stored, so a restart neither repeats nor loses an alert.
  - Stale quotes never fire. A switch between spot and perpetual prices does not count as a move.
  - Messages show the price time and the delay. IDX alerts are about 10 minutes late.
- **Security:** these are the first endpoints that write data.
  - `PERSONAL_FEATURES=true` enables them. The default is off.
  - They accept only JSON from our own origin, so another website cannot create alerts through the owner's browser.
  - At most 50 alerts. Messages go only to the chat set in the environment.
  - The bot token is part of Telegram's URLs, so URLs must be stripped from error logs.
- **Needs from the owner:** a bot token from @BotFather and a chat ID, both in `.env`. Steps are in [SETUP.md](SETUP.md#3-connect-telegram).
- **Limit:** alerts work only while the backend runs. On a laptop they stop when it sleeps, so this phase is most useful together with Phase 6.
- **Done when:** a real alert reaches Telegram once, and tests cover firing, re-arming, restarts, stale prices, and failed deliveries.

### Phase 10: Portfolio

Holdings with profit and loss, live in Rupiah.

- **Records:** buy and sell transactions with quantity, price, fee, and date. Holdings are calculated from them, never typed in.
- **Units:** IDX shares can be entered in lots of 100. Gold can be entered in grams.
- **Shows:** value, average cost, unrealized and realized profit, today's change, and the share of each asset.
- **Correctness:**
  - `Decimal` throughout, with average cost as the method. Selling more than is held is rejected.
  - USD and USDT values convert at the current USD/IDR rate. USDT is treated as one dollar, and the page says so.
  - The exchange rate at purchase is stored, so currency gains are not mistaken for price gains.
  - Delayed and closed prices keep their labels. Tax and dividends are not included at first.
- **Security:** same protections as Phase 9. Amounts can be hidden with one click. Backups contain this data, so they must be stored privately.
- **Not included:** stock splits. Older purchases are entered with today's share count and price.
- **Done when:** results match a hand-calculated example for each currency, including partial sales and fees, and a CSV export restores the same holdings.

### Phase 11: Event calendar

Upcoming dates that often move prices, with a Telegram reminder the day before.

| Event | Source | Checked 26 December 2026 |
|---|---|---|
| Fed meetings | federalreserve.gov | Works, 2027 dates listed |
| Bank Indonesia meetings | Entered by hand once a year | 2027 dates published in the press; bi.go.id did not respond to our request |
| Past dividends | Yahoo Finance chart data | Works for BBRI, BBCA, and NVDA |
| Upcoming dividends | Entered by hand, in `events.csv` or on the asset page | Yahoo lists them only after the fact, and the IDX site blocks automated access |
| NVDA earnings | Finnhub, once a key exists | Not tested. Yahoo's calendar needs a login |

- **Backend:** an `events` table with the source of each date, a yearly import file, and a daily Fed check.
- **Frontend:** a "Coming up" strip on the dashboard, events on each asset page, and dividend dates marked on charts. A price drop on an ex-dividend date is expected, and the chart should explain it.
- **Done when:** every event shows its source, and a missing year produces a visible warning instead of an empty calendar.

### Phase 12: Chart comparison and news markers

- **Comparison:** up to four assets on one chart as percentage change from the start of the range, on a single axis.
  - Each asset stays in its own currency at first, and the page says so. An "in Rupiah" option needs USD/IDR history, which must be stored first.
  - Markets trade on different days, so lines use the last known close instead of dropping days.
- **News markers:** dots on the chart where price-moving stories were published. Selecting one opens the headline.
  - The wording is "published around this time", never "caused by".
  - Stories are kept for 60 days and collection began in December 2026, so older ranges have no markers.
- **Done when:** the comparison palette passes the color-blind check, and both features work with a keyboard and on a phone.

### Phase 13: Daily AI summary

A short morning brief on what moved, why it may have, and what is coming up.

- **Input:** our own prices, events, and stored headlines. The outlook is left out, because it may not be shown without its track record.
- **Correctness:** numbers are inserted by our code, not written by the model. Every claim links to its headline. If the service fails, the page works as before.
- **Security:** headlines are untrusted text and may contain instructions aimed at the model. The model gets no tools, and its output is shown as plain text only.
- **Cost:** one call a day, with a hard monthly limit of $5 by default. At the prices of 26 December 2026 ($4 per million input tokens and $20 per million output tokens), a day is estimated at $0.05 to $0.08, so about $2 a month. A single call cannot cost more than about $0.40.
- **Needs from the owner:** an API key; see [Setup](SETUP.md#8-daily-ai-summary).
- **Done when:** a week of summaries has been read against its sources without invented facts.

### Phase 14: Custom watchlist

Assets can be added and removed on the page instead of in code.

- **Search:** by name or ticker, for Indonesian stocks, US stocks and ETFs, and Binance coins.
- **Backend:** one shared list that every job follows without a restart, checks before an asset is added, and a limit of 30 assets.
- **Frontend:** a watchlist page, opened from the dashboard.
- **Correctness:** a coin with the same ticker as another must not get the wrong price, and removing an asset must not break the portfolio.
- **Security:** the same protections as Phase 9, plus a lower rate limit, because searches call outside sources.
- **Done when:** an asset from each market can be added from the real sources and shows its price, chart, and news without a restart.

### Phase 15: Portfolio history (proposed)

- The portfolio's value over time, compared with an index or with holding Bitcoin.
- Needs daily USD/IDR history, which would also allow the "in Rupiah" comparison left open in Phase 12.

### Order and dependencies

1. **Phase 9 first.** It adds the write protections and the Telegram sender that later phases reuse.
2. **Phase 10** needs the write protections.
3. **Phase 11** needs the Telegram sender for reminders.
4. **Phase 12** depends only on what exists, so it can move earlier.
5. **Phase 13 last.** It is better with events, and it is the only phase that costs money.

Phase 6 (VPS) is best done before or right after Phase 9.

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
| Outlook honesty | On 26 December 2026 the signals did about as well as chance for most assets: BTC rose after 51.7% of "down" days against 50.7% of all days. The page says so. The price range held 67% to 76% of the time |
| Outlook and news stay separate | Headlines are not scored as good or bad, because keyword rules cannot judge that reliably |
| News source | Google News RSS. Its terms allow personal, non-commercial use only, so it must be replaced before a public release |
| Personal data without a login | Alerts and the portfolio are protected by private network access and are off by default. Adding a login is needed before anyone else uses them |
| Alerts without Telegram | They still fire and are listed on the page, so the feature works before a bot exists |
| Portfolio values | Calculated in the backend and polled every 5 seconds, so money is never handled as floats in the browser |
| Gold quantities | Grams only, because local gold is sold by the gram |
| CSV import | Adds only rows that are not recorded yet, so it both restores and extends a portfolio |
| Comparison ranges | One week and longer. Exchanges are open at different hours, so a one-day comparison would say nothing |
| Dividend reminders | Sent on the last trading day that includes the dividend. The calendar day before an ex-date can be a holiday, when it is too late |
| Alert channel | Telegram: free, reaches the phone, and was reachable from the local network on 26 December 2026 |
| AI provider | Claude Opus 5.6 through the official Rust SDK. Chosen for accuracy with untrusted headlines, since one call a day keeps it cheap. Anthropic keeps the requests for 30 days; they hold only public data |
| AI spending limit | $5 a month, reserved in the database before each call. The owner can change it in the settings |
| Summary numbers | A text with any digit in it is dropped, so an invented figure cannot reach the page |
| Watchlist limit | 30 assets, to stay polite to free sources that could block us |
| Coin names | From Yahoo, because Binance publishes only tickers. A price check makes sure both mean the same coin |
| Removing assets | Hides them and keeps their history, so a mistake is easy to undo. Alerts are deleted |
| Language | Rules, plan, docs, and code comments are in English |
