# Market Tracer

A personal dashboard for tracking stock, crypto, and gold prices as they move.

**Tracked:** BBRI, BBCA, BBNI, BMRI, NVDA, BTC, ETH, SOL, HYPE, and gold (XAU) at first. Search for other Indonesian stocks, US stocks and ETFs, and Binance coins to track up to 30.

- Crypto prices stream live. IDX prices are about 10 minutes late, and every price says so.
- Candlestick charts from 1 day to 5 years.
- Up to four assets on one chart, as percentage change.
- News dots and dividend dates on the price charts.
- A technical outlook for each asset, with its own track record.
- Upcoming central bank meetings, dividends, and earnings, with Telegram reminders.
- An optional morning brief written by AI, with a link to the headline behind every claim.
- News on topics that can move prices, by asset and asset class.
- Price alerts, on the page and by Telegram.
- A portfolio with profit and loss in Rupiah, split into price and currency gains.
- Gold in USD per ounce and IDR per gram.
- A 24-hour view of which markets are open.

**Stack:** Rust (Axum), PostgreSQL, Redis, and React (TypeScript, Vite).

## Run it

First time? Follow [Setup from zero](docs/SETUP.md). It covers what to install, both ways to run the app, Telegram, and the AI summary.

Everything in Docker, at http://127.0.0.1:8088:

```sh
cp .env.example .env    # then set both passwords
docker compose up -d --build --wait
```

Or each service on its own, at http://localhost:5173:

```sh
docker compose -f docker-compose.dev.yml up -d --wait   # Redis and a test database
cp backend/.env.example backend/.env                    # then set DATABASE_URL
(cd backend && cargo run)                               # terminal 1
(cd frontend && npm ci && npm run dev)                  # terminal 2
```

## Test

```sh
(cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)
(cd frontend && npm run format:check && npm run lint && npm test && npm run build)
./scripts/check-file-length.sh
```

Backend integration tests use the disposable database from `docker-compose.dev.yml`, never `DATABASE_URL`.

## Documents

- [Setup from zero](docs/SETUP.md)
- [Plan, decisions, and phase status](docs/PLAN.md)
- [Architecture, API, and data](docs/ARCHITECTURE.md)
- [Deployment and backups](docs/DEPLOYMENT.md)
- [Development rules](CLAUDE.md)

Prices may be delayed and are not investment advice.
