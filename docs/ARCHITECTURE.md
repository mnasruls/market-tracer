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
| News | Google News RSS | Two searches per asset every 30 min |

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

## API

All routes are read-only. Prices are decimal strings and times are UTC.

| Endpoint | Returns |
|---|---|
| `GET /api/v1/instruments` | Tracked assets |
| `GET /api/v1/quotes` | Latest price of each asset |
| `GET /api/v1/markets` | Open state, next change, and sessions around now |
| `GET /api/v1/sparklines` | Up to 60 recent closes per asset |
| `GET /api/v1/instruments/{symbol}/candles?range=` | Candles for `1d`, `1w`, `1m`, `1y`, or `5y` |
| `GET /api/v1/instruments/{symbol}/outlook` | Technical outlook, or null without enough history |
| `GET /api/v1/news` | 12 newest stories. Optional `symbol` or `asset_class` |
| `GET /api/v1/stream` | Server-sent events: one `snapshot`, then a `quote` per update |
| `GET /health/live`, `GET /health/ready` | Health. Redis is reported but optional |
| `GET /metrics` | Prometheus text: open streams, seconds since each price |

nginx only proxies `/api/`, so health and metrics stay internal. Errors look like `{"error": "unknown symbol"}`.

## Data

- `instruments`: display details plus which source supplies prices and history. To add an asset from an existing source, insert a row in a new migration.
- `candles`: 5-minute rows, pruned after 35 days, and daily rows, kept forever. Longer bins are computed in SQL.
- `news`: one row per asset and headline, pruned after 60 days.
- Redis keys: `quote:{symbol}` (no expiry), `candles:{symbol}:{range}` (1 min for `1d`, otherwise 5 min), `sparklines` (1 min), `outlook:{symbol}` (5 min).
- If Redis is down, prices still flow from memory and charts read Postgres.

## Frontend (`frontend/src`)

| Path | Responsibility |
|---|---|
| `api/quoteStore.ts` | Event stream connection, reconnects, latest quotes |
| `api/client.ts` | REST queries |
| `features/dashboard/` | Market hours and price cards |
| `features/detail/` | Asset page, chart, data table |
| `components/`, `lib/` | Shared UI, formatting, theme, and pins |
| `index.css` | Design tokens for the dark and light themes |

- Each card subscribes to its own symbol, so one update re-renders one card.
- Live quotes extend the last candle, unless the chart and quote measure different things (spot against futures).
- While disconnected, every price is shown as stale.

## Security

- Per client: 120 requests a minute and 10 event streams. In total: 200 streams.
- Symbols and ranges are checked against known values. Users never influence outbound URLs.
- Outbound calls are HTTPS only, without redirects, with timeouts and a 4 MB limit.
- In production the app's database role cannot change the schema, and Postgres and Redis are on a network with no outside access.
- nginx sets a strict content security policy and overwrites `X-Real-IP`, which the backend trusts only when `TRUST_PROXY=true`.
