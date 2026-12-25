# Market Tracer

A personal dashboard for tracking stock, crypto, and gold prices as they move.

**Tracked:** BBRI, BBCA, BBNI, BMRI, NVDA, BTC, ETH, SOL, HYPE, and gold (XAU).

- Crypto prices stream live. IDX prices are about 10 minutes late, and every price says so.
- Candlestick charts from 1 day to 5 years.
- A technical outlook for each asset, with its own track record.
- News on topics that can move prices, by asset and asset class.
- Gold in USD per ounce and IDR per gram.
- A 24-hour view of which markets are open.

**Stack:** Rust (Axum), PostgreSQL, Redis, and React (TypeScript, Vite).

## Run it for development

You need Rust 1.98, Node 26, Docker, and a Postgres database.

```sh
docker compose -f docker-compose.dev.yml up -d --wait   # Redis and a test database

cp backend/.env.example backend/.env                    # then set DATABASE_URL
(cd backend && cargo run)                               # http://127.0.0.1:8090

(cd frontend && npm ci && npm run dev)                  # http://localhost:5173
```

The backend creates its tables on startup, then downloads price history. The first download takes about half a minute.

## Test

```sh
(cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)
(cd frontend && npm run format:check && npm run lint && npm test && npm run build)
./scripts/check-file-length.sh
```

Backend integration tests use the disposable database from `docker-compose.dev.yml`, never `DATABASE_URL`.

## Run the full app in Docker

```sh
cp .env.example .env    # then set both passwords
docker compose up -d --build --wait
```

Open http://127.0.0.1:8088. For a server, see [Deployment](docs/DEPLOYMENT.md).

## Documents

- [Plan, decisions, and phase status](docs/PLAN.md)
- [Architecture, API, and data](docs/ARCHITECTURE.md)
- [Deployment and backups](docs/DEPLOYMENT.md)
- [Development rules](CLAUDE.md)

Prices may be delayed and are not investment advice.
