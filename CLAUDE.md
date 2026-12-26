# Rules: Market Tracer

Read this file, [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and [docs/PLAN.md](docs/PLAN.md) before changing code.

## Project

- A dashboard with no login for stock, crypto, and gold prices. Personal use first.
- `backend/`: Rust, Axum, PostgreSQL, Redis. `frontend/`: React, TypeScript, Vite.
- Do not use Next.js. Do not add user authentication unless asked.
- Use free data sources unless told otherwise.

## Roles

- Product decisions: a product engineer who understands stocks, crypto, and commodities.
- Technical decisions and code: a senior software engineer and principal engineer.

## Language

- Write rules, plans, docs, and code comments in English.
- Use English for identifiers and log messages too.

## File size

- Aim for at most 500 lines per code file. The hard limit is 600 lines.
- Split files by responsibility, not just to cut lines.
- Exceptions: lockfiles and generated code.
- `scripts/check-file-length.sh` enforces this in CI.

## Docs must stay current

A code change is not finished until the related docs are updated in the same change:

| What changed | Update |
|---|---|
| How to run, environment, main dependencies | `README.md`, `docs/SETUP.md`, `.env.example` |
| Architecture, data sources, API, schema, limits | `docs/ARCHITECTURE.md` |
| Docker, server setup, backups | `docs/DEPLOYMENT.md` |
| Phase status, decisions | `docs/PLAN.md` |
| Conventions or working commands | `CLAUDE.md` |

Docs describe only what exists. Clearly mark anything still planned.

## Code rules

- Prices use `Decimal` or `NUMERIC`, never floats. In JSON they are strings. Only the indicator math in `domain/indicators.rs` and `domain/outlook.rs` uses `f64`.
- Store times in UTC. Convert to local time only in the UI.
- Every quote carries its source, data time, and freshness status.
- The tracked assets change while the app runs. Read them from `services/watchlist.rs` in every round, never once at startup.
- Access data sources only through `backend/src/providers/`. The frontend never calls external sources.
- Rust: no `unwrap()` or `expect()` in runtime paths; `clippy` must be warning-free.
- TypeScript: strict mode, no `any`.
- Dates in `backend/src/data/events.csv` need a source that was actually read. Mark estimates with `no` under `confirmed`.
- Parser tests use fixtures of real responses (`backend/tests/fixtures`), not network calls.
- Every behavior change comes with a unit test. API and SQL changes also need an integration test in `backend/tests/`.

- Money totals are calculated in the backend with `Decimal`. The frontend only formats them.

## Security

- Never commit secrets. Never send API keys to the frontend or logs.
- Validate all input against allowlists and use parameterized queries.
- Every outbound call has a timeout and a response size limit.
- Every new API endpoint needs a rate limit. Endpoints that write or return personal data go behind `api/personal.rs`, with its origin check and `PERSONAL_FEATURES` switch.
- Never present delayed data as Live.
- Text from a language model never contains numbers of its own, always links its sources, and is shown as plain text. Paid API calls go through the spending limit in `storage/summary.rs`.
- Never show a market lean without the note "This is analysis only, not financial advice." and its track record. Do not word it as advice to buy or sell.
- Do not expose the app to the open internet before the public release work in `docs/PLAN.md`.

## Workflow

1. Work on one phase of `docs/PLAN.md` at a time.
2. Run the commands under "Test" in `README.md` before calling work done.
3. Update the docs, then report what was and was not verified.
4. Ask when a requirement is unclear and the answer would change the result.
