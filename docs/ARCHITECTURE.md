# Architecture

How the code works today. For what is planned, see [PLAN.md](PLAN.md).

```text
Binance WS ───┐
Hyperliquid ──┤ (fallback)                ┌─> Redis (latest prices, chart cache)
Yahoo ────────┼─> providers ─> Hub ───────┼─> SSE ─> React
gold-api ─────┘               (memory)    └─> REST ─> React
Binance, Yahoo ─> history service ─> PostgreSQL ─> candle endpoints
```

The browser only talks to our backend. One set of background jobs feeds everyone, so more viewers do not mean more calls to the sources.

## Backend (`backend/src`)

| Path | Responsibility |
|---|---|
| `main.rs`, `config.rs` | Startup, shutdown, environment settings |
| `domain/` | Quotes, candles, trading sessions, holidays. No I/O |
| `domain/quote.rs` | Decides `live`, `delayed`, `closed`, or `stale` |
| `domain/indicators.rs`, `domain/outlook.rs` | Technical indicators, the outlook, and its track record |
| `domain/news.rs` | Which headlines matter, and their topics |
| `providers/` | One adapter per source. Only place that knows wire formats |
| `services/hub.rs` | Latest quotes in memory and fan-out to browsers |
| `services/ingest.rs` | Streaming and polling jobs |
| `services/history.rs` | Candle backfill, updates, and pruning |
| `services/news.rs` | News searches every 30 minutes |
| `domain/alert.rs`, `services/alerts.rs` | When alerts fire, their messages, and delivery |
| `domain/portfolio.rs`, `domain/trade_csv.rs` | Holdings and profit from recorded trades, and the CSV format |
| `domain/event.rs`, `services/events.rs` | The event calendar and its reminders |
| `data/events.csv` | Dates kept by hand |
| `domain/summary.rs`, `services/summary.rs` | The daily summary: its instructions, the checks on its text, and when it is written |
| `services/watchlist.rs` | The tracked assets, shared by the API and every job |
| `domain/listing.rs`, `services/listing.rs` | Finding new assets and checking them |
| `services/task.rs` | Restarts failed jobs; reconnect delays |
| `storage/` | Postgres queries and the Redis cache |
| `api/` | Routes, event stream, rate limits, errors |

### Sources

| Data | Source | How |
|---|---|---|
| Crypto prices | Binance spot | WebSocket ticker, about once a second |
| Crypto fallback | Hyperliquid perpetuals | Polled every 5 s, only for symbols Binance has not updated for 20 s |
| Stocks | Yahoo Finance | Polled every 30 s while the exchange is active, every 15 min otherwise |
| Gold spot | gold-api.com | Polled every 30 s |
| USD/IDR | Yahoo Finance | Every 5 min |
| Crypto candles | Binance spot | Every 5 min |
| Stock and gold candles | Yahoo Finance | Every 5 min while the market is active |
| Past USD/IDR | Yahoo Finance | On request, to fill in the transaction form |
| Fed meetings | federalreserve.gov calendar page | Daily |
| Past dividends | Yahoo Finance | Daily |
| Asset search | Yahoo Finance search, plus the list of Binance pairs for coins | Only when the owner searches or adds |
| News | Google News RSS | Two searches per asset every 30 min |
| Daily summary text | Claude API (`claude-opus-5-6`) through the official Rust SDK | Once a day, only with a key |

A full candle sync runs at startup and every 24 hours. It also picks up stock-split adjustments.

### Traps in the source data

- `api.binance.com` is blocked on some Indonesian networks. We use the `binance.vision` market-data hosts.
- Yahoo's `chartPreviousClose` is wrong for ranges over one day, and can equal the current price after the close. `regularMarketChangePercent` wins when they disagree.
- Yahoo stamps the newest candle with the last trade time. Candles are aligned to their period to avoid duplicates.
- Yahoo can append a zero-volume candle after the close with an after-hours price. It is dropped.
- Gold has no free spot reference, so its percentage change and its charts come from COMEX futures and are labelled that way.

### Status rules

- `live`: a real-time source, updated recently.
- `delayed`: a source that publishes late. Never shown as live.
- `closed`: outside trading hours, or the exchange has no trades today 20 minutes after opening. The second rule covers holidays missing from our calendar.
- `stale`: the source has gone quiet for longer than expected.

IDX and Nasdaq holidays are listed in `domain/holidays.rs`. **IDX is covered through 2027 and Nasdaq through 2028; extend the lists each year.**

### Outlook

- Uses completed daily candles only, so it changes once per trading day.
- Seven indicators each vote up, down, or neutral: 200-day average, 20/50-day averages, MACD, RSI, Bollinger bands, ADX, and on-balance volume. An indicator without enough history does not vote.
- The lean is up or down when at least a third of the votes, net, agree. Otherwise it is mixed.
- The typical range is one standard deviation of the last 30 daily returns, scaled to 5 days.
- The track record replays the same rules over stored history without looking ahead. It needs 30 past cases. Neighbouring days overlap, so the real evidence is weaker than the case count suggests, and trading costs are ignored.
- Gold is analyzed on futures prices.

### News

- A headline is kept when it names the asset and contains a topic word. Both lists use whole words in English and Indonesian.
- Topics describe the subject, never whether it is good or bad for the price.
- To tune it: search terms and asset names are columns on `instruments`; topic words are in `domain/news.rs`.

### Alerts

- Every hub update is checked against the alerts stored for that symbol. Stale prices are ignored.
- Firing sets `disarmed_at` and writes the message to `alert_events` in one SQL statement, so a restart neither loses nor repeats an alert.
- An alert re-arms when the price moves back by 0.5% of the target. For percentage alerts the margin is 0.5 points, or half the target if that is smaller. Percentage alerts on stocks and gold also start over each trading day.
- An alert whose condition is already true when created starts disarmed.
- A perpetual price must pass the target by the same margin to fire, so a switch from spot does not look like a move.
- Messages are sent separately, with retries after 5 seconds up to about 10 minutes, for 6 hours. A rejected token or chat is not retried. A crash between sending and recording can repeat a message.

### Event calendar

| Dates | Maintained by |
|---|---|
| Fed decisions | Read from the Fed's page every day |
| Dividends that took place | Yahoo Finance, every day |
| Bank Indonesia decisions, announced dividends, estimated earnings | `backend/src/data/events.csv`, applied at startup |
| Anything else for a stock | The owner, on the asset page |

- **Extend `events.csv` with the Bank Indonesia dates every December.** From November on, the page and the log warn when next year's Fed or Bank Indonesia dates are missing.
- Each sync replaces its own future rows, so moved dates disappear. It never touches rows of another origin, except that Yahoo corrects the amount of a dividend once it has taken place.
- Two-day meetings are listed on their second day, when the decision is published. The Fed publishes at 14:00 in Washington, which is 01:00 or 02:00 the next day in Jakarta.
- Dividends are listed by ex-date. The last trading day before it comes from our holiday calendar.
- Reminders are sent from 09:00 Jakarta time on the day before, or on the last trading day that includes a dividend. They use the same delivery queue as alerts and need `PERSONAL_FEATURES=true`.
- Unconfirmed dates are labelled as estimates everywhere.

### Daily summary

- Off unless `ANTHROPIC_API_KEY` is set. Without a summary, the dashboard simply has no brief.
- Written from 07:15 Jakarta time, when New York has closed and the crypto day (UTC) is complete. A computer that was asleep catches up later the same day. It waits until yesterday's prices and at least one headline from the last 72 hours are stored.
- The service receives each asset's last daily change, up to 6 headlines per asset with their publishers, and the events of the next 7 days. It never receives the portfolio, alerts, or anything else about the owner.
- The technical outlook is not sent, because a lean may not be shown without its track record.
- **The model writes sentences only.** Prices, percentages, dates, and links are added by our code. A text is dropped when it contains a digit, "percent", markup, or a link, is longer than 400 characters, cites nothing, cites an unknown id, or cites a headline about another asset. These checks cannot tell whether a sentence describes its headline correctly, so the page links every source and says that AI can be wrong.
- **Spending:** `summary_calls` records each request at its highest possible cost before it is sent, and corrects it when the reply arrives. A request that could pass `SUMMARY_MONTHLY_LIMIT_USD` is not sent. A lost reply keeps the highest cost.
- At most two paid requests a day, at least 30 minutes apart. The second is made only when the first gives nothing usable. Requests the service refuses, or that never reach it, are free and may be repeated.
- The prices per token are constants in `providers/claude.rs`. **Update them together with the model.** There is no automatic fallback to another model, because its price would break the limit.

### Watchlist

- The seed data has ten assets. The owner can add up to 30 in total: Indonesian stocks, US stocks and ETFs, and coins that trade against USDT on Binance.
- `services/watchlist.rs` holds the current list. Jobs read it in every round and wake up when it changes, so prices, five years of history, dividends, and news of a new asset arrive without a restart. News can wait for a round that is already running.
- Before an asset is added, its Yahoo chart must show a supported exchange and a price. Different coins can share a ticker, so a coin is accepted only when Yahoo's and Binance's prices are within 5% of each other.
- Tickers can also clash between markets. The second one gets a suffix: `-ID`, `-US`, or `-COIN`. For example, with the coin SUI on the list, the US stock becomes `SUI-US`.
- For the same reason, a fallback price from Hyperliquid is ignored when it is more than 20% from the last known price.
- Names lose legal forms such as "Tbk" and "Inc.". News searches use the ticker and the name. A ticker counts only in capitals, because many are ordinary words. The settings are columns on `instruments` and can be tuned there.
- Removing an asset hides it and deletes its alerts. Candles, news, and events are kept, and adding it again restores it with its old settings.
- An asset with transactions cannot be removed, because the portfolio needs its price. Gold cannot be removed, because its job supplies the exchange rate.
- The daily summary shares about 60 headlines among all assets, between 2 and 6 each, so a longer list costs little more.

### Portfolio

- Only transactions are stored. `domain/portfolio.rs` replays them for every request, so holdings can never disagree with them.
- The method is average cost, with fees included. Trades have no time of day, so purchases count before sales on the same date.
- Quantities are shares, coins, or grams of gold. The form converts IDX lots to shares. Gold is valued at the spot price per gram, not a shop's price.
- Each amount is tracked in Rupiah and in the asset's own currency (USDT counts as a dollar), using the exchange rate stored with the trade. The currency gain is the dollar cost times the change in the rate; the rest of the profit is the price gain.
- The current rate comes from the gold job, which refreshes it every 5 minutes. Without a rate or a price, a holding is left out of the totals and named in `unpriced`.
- "Latest change" applies each asset's own percentage change to what is held now, and ignores moves in the exchange rate.
- Adding, importing, and deleting take a database lock and replay the trades first. Anything that would sell more than was held on that date is refused.
- Importing skips rows that are already recorded, so the same file can be imported twice. It adds every new row or none.
- Stock splits, dividends, and tax are not handled. Shares bought before a split must be entered with today's share count and price.

## API

Prices are decimal strings and times are UTC.

| Endpoint | Returns |
|---|---|
| `GET /api/v1/instruments` | Tracked assets |
| `GET /api/v1/quotes` | Latest price of each asset |
| `GET /api/v1/markets` | Open state, next change, and sessions around now |
| `GET /api/v1/sparklines` | Up to 60 recent closes per asset |
| `GET /api/v1/instruments/{symbol}/candles?range=` | Candles for `1d`, `1w`, `1m`, `1y`, or `5y` |
| `GET /api/v1/instruments/{symbol}/outlook` | Technical outlook, or null without enough history |
| `GET /api/v1/instruments/{symbol}/news` | Up to 300 stored stories about one asset, to mark its chart |
| `GET /api/v1/news` | 12 newest stories. Optional `symbol` or `asset_class` |
| `GET /api/v1/events` | Dates in the next 120 days and missing years. With `symbol`, only what concerns that asset, plus its past dividends |
| `GET /api/v1/summary` | The newest daily summary from today or yesterday, or null |
| `GET /api/v1/stream` | Server-sent events: one `snapshot`, then a `quote` per update |
| `GET /api/v1/features` | Whether personal features are on |
| `GET /api/v1/alerts` | Alerts and the 20 newest messages |
| `POST /api/v1/alerts` | Creates an alert from `symbol`, `condition` (`above`, `below`, `move`), `target`, and optional `note` |
| `PATCH /api/v1/alerts/{id}` | Pauses or resumes with `{"paused": true}` |
| `DELETE /api/v1/alerts/{id}` | Deletes an alert |
| `POST /api/v1/alerts/test` | Sends a test message to Telegram |
| `POST /api/v1/events` | Adds a dividend or earnings date for a stock |
| `DELETE /api/v1/events/{id}` | Deletes a date the owner added |
| `GET /api/v1/watchlist/search?q=` | Assets that could be added |
| `POST /api/v1/watchlist` | Adds the asset with a `listing` from the search |
| `DELETE /api/v1/watchlist/{symbol}` | Stops tracking an asset and deletes its alerts |
| `GET /api/v1/portfolio` | Totals, holdings, exchange rate, and transactions |
| `POST /api/v1/portfolio/transactions` | Records a purchase or sale |
| `DELETE /api/v1/portfolio/transactions/{id}` | Deletes one |
| `GET /api/v1/portfolio/rate?date=` | USD/IDR on a past date |
| `GET /api/v1/portfolio/export` | All transactions as CSV |
| `POST /api/v1/portfolio/import` | Adds transactions from a CSV body of up to 256 KB |
| `GET /health/live`, `GET /health/ready` | Health. Redis is reported but optional |
| `GET /metrics` | Prometheus text: open streams, seconds since each price |

The alert, portfolio, and watchlist routes, and changes to events, exist only with `PERSONAL_FEATURES=true`. nginx only proxies `/api/`, so health and metrics stay internal. Errors look like `{"error": "unknown symbol"}`.

## Data

- `instruments`: display details, news settings, and which source supplies prices and history. Removed assets stay with `active = false`.
- `candles`: 5-minute rows, pruned after 35 days, and daily rows, kept forever. Longer bins are computed in SQL.
- `news`: one row per asset and headline, pruned after 60 days.
- `alerts`: at most 50 rows, with their armed state.
- `alert_events`: one row per fired alert, with its message and delivery state. Kept after the alert is deleted.
- `events`: one row per kind, asset, and date, with its source and origin.
- `summaries`: one checked summary per day in Jakarta, as JSON.
- `summary_calls`: every request to the Claude API with its cost in US dollars.
- `transactions`: purchases and sales, at most 2,000.
- Redis keys: `quote:{symbol}` (no expiry), `candles:{symbol}:{range}` (1 min for `1d`, otherwise 5 min), `sparklines` (1 min), `outlook:{symbol}` (5 min).
- If Redis is down, prices still flow from memory and charts read Postgres.

## Frontend (`frontend/src`)

| Path | Responsibility |
|---|---|
| `api/quoteStore.ts` | Event stream connection, reconnects, latest quotes |
| `api/client.ts` | REST queries |
| `features/dashboard/` | Market hours and price cards |
| `features/compare/` | Several assets on one percentage chart |
| `features/detail/` | Asset page, chart, data table |
| `features/alerts/` | Alert form and the alerts page |
| `features/events/` | Upcoming dates and the form to add one |
| `features/watchlist/` | Searching, adding, and removing assets |
| `features/summary/` | The morning brief on the dashboard |
| `features/portfolio/` | Portfolio page, transaction form, import and export |
| `components/`, `lib/` | Shared UI, formatting, theme, and pins |
| `index.css` | Design tokens for the dark and light themes |

- Each card subscribes to its own symbol, so one update re-renders one card.
- Live quotes extend the last candle, unless the chart and quote measure different things (spot against futures).
- The comparison starts at the first moment every chosen asset has a price, and each asset keeps its last known close while its market is closed. It uses the ordinary candle endpoint. Each asset stays in its own currency.
- Comparison colors belong to slots, so removing one asset does not recolor the others. The colors (`--series-1` to `--series-4`) were checked for color blindness in every pair, on both themes. Check again before changing them.
- News dots are grouped per hour on one-day charts, per day on week and month charts, and per candle beyond that. A dot says when a story was published, never that it moved the price. Buttons under the chart open every dot without a mouse.
- While disconnected, every price is shown as stale.

## Security

- Per client: 120 requests a minute, 20 asset searches and additions a minute, and 10 event streams. In total: 200 streams.
- Symbols and ranges are checked against known values. The only user input in outbound requests is the asset search text, sent as an encoded parameter, and a listing name that must match a strict pattern. Both go to fixed hosts and need personal features.
- Alert, portfolio, and watchlist routes require a `Host` from `WEB_ORIGINS`, which stops DNS rebinding. Writes also require a matching `Origin`, which stops other websites from writing through the owner's browser. Neither replaces a login: anyone who can open the page can see the portfolio and manage alerts. Their responses are never cached.
- Telegram messages go only to the chat in the settings. The bot token is part of Telegram's URLs, so URLs are removed from request errors.
- Headlines are untrusted text, and one could try to instruct the model that writes the summary. The model has no tools, its text is checked as described above, and the page shows it as plain text. The API key stays in the backend.
- Request bodies are limited to 1 KB, except for the CSV import.
- Outbound calls are HTTPS only, without redirects, with timeouts and a limit of 4 MB (1 MB for the Claude API).
- In production the app's database role cannot change the schema, and Postgres and Redis are on a network with no outside access.
- nginx sets a strict content security policy and overwrites `X-Real-IP`, which the backend trusts only when `TRUST_PROXY=true`.
