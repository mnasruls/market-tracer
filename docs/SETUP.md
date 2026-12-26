# Setup from zero

Everything needed to run Market Tracer on your own computer and receive price alerts in Telegram. For a server, see [DEPLOYMENT.md](DEPLOYMENT.md).

## 1. What to prepare

| Need | For | Required |
|---|---|---|
| [Docker Desktop](https://www.docker.com/products/docker-desktop/) | Both ways of running the app | Yes |
| Claude API key | The daily AI summary ([step 8](#8-daily-ai-summary)). Costs money | No |
| Telegram bot token and chat ID | Alerts on your phone ([step 3](#3-connect-telegram)) | No. Without them, alerts appear on the page only |
| [Rust](https://rustup.rs) 1.98 and [Node](https://nodejs.org) 26 | Running the backend and frontend separately | Only for option B |
| A PostgreSQL database | Same | Only for option B. Docker brings its own for option A |

Not needed: accounts or API keys for prices and news. A Finnhub key and a server may come later; see [PLAN.md](PLAN.md).

## 2. Run the app

Run all commands from the project folder. The two options use separate databases, so an alert created in one does not appear in the other.

### Option A: everything in Docker

The simplest way to use the app.

1. Create the settings file, unless `.env` already exists:

   ```sh
   cp .env.example .env
   ```

   Set `OWNER_DB_PASSWORD` and `APP_DB_PASSWORD` to two different values from `openssl rand -hex 24`. Do not change them after the first start, because the database keeps the original ones.
2. Start it. The first build takes several minutes:

   ```sh
   docker compose up -d --build --wait
   ```
3. Open http://127.0.0.1:8088.

| To | Run |
|---|---|
| Apply a change to `.env` | `docker compose up -d --wait` |
| Apply a code change | `docker compose up -d --build --wait` |
| Read the backend log | `docker compose logs -f backend` |
| Stop, keeping the data | `docker compose down` |

Do not add `-v` to `down`: it deletes the database.

### Option B: backend and frontend separately

For changing code. Each service runs in its own terminal.

1. Start Redis and the test database:

   ```sh
   docker compose -f docker-compose.dev.yml up -d --wait
   ```
2. Create an empty PostgreSQL database, then the settings file, unless `backend/.env` already exists:

   ```sh
   cp backend/.env.example backend/.env
   ```

   Set `DATABASE_URL`. Add `?sslmode=disable` to the end if your local database has no TLS.
3. Terminal 1, the **backend**:

   ```sh
   cd backend
   cargo run
   ```

   It creates its tables and downloads price history, about half a minute the first time. Check it with `curl http://127.0.0.1:8090/health/ready`.
4. Terminal 2, the **frontend**:

   ```sh
   cd frontend
   npm ci
   npm run dev
   ```
5. Open http://localhost:5173. Use `localhost` here, not `127.0.0.1`.

Stop each service with Ctrl+C. The frontend reloads by itself after a change; restart the backend after changing its code or `backend/.env`.

## 3. Connect Telegram

Put the values in `.env` for option A, or `backend/.env` for option B. The examples use `.env`.

1. In Telegram, open [@BotFather](https://t.me/BotFather) and check for the blue verified mark.
2. Send `/newbot`. Choose any name, then a username that ends in `bot`.
3. BotFather replies with a token like `123456789:AAExampleExample`. Put it in the file:

   ```sh
   TELEGRAM_BOT_TOKEN=123456789:AAExampleExample
   ```
4. Open your new bot in Telegram and send it any message, such as `hi`. A bot cannot write to you first.
5. Find your chat ID. For option B, add `backend/.env` to the end of the command:

   ```sh
   ./scripts/telegram-chat-id.sh
   ```

   If it prints several numbers, other people have also written to the bot. Yours is shown by [@userinfobot](https://t.me/userinfobot).
6. Add the number to the same file, and check that alerts are switched on:

   ```sh
   TELEGRAM_CHAT_ID=123456789
   PERSONAL_FEATURES=true
   ```
7. Restart: `docker compose up -d --wait` for option A, or stop and rerun `cargo run` for option B.
8. Open **Alerts** in the app and press **Send a test message**.

Treat the token like a password: anyone who has it controls the bot. Never put it in chat, screenshots, or Git. If it leaks, send `/revoke` to BotFather and use the new one.

## 4. Test an alert

1. Open Bitcoin. Crypto trades all day, so it is the quickest to test.
2. Under **Alert me**, choose **Rises to** and enter a price slightly above the current one.
3. Wait for the price to reach it. The message appears in Telegram and under **Alerts**.

What to expect:

- An alert fires once. It can fire again after the price moves back by 0.5% of the target, or by up to 0.5 points for percentage alerts. Percentage alerts on stocks and gold also start over each trading day.
- If the price is already past the target when you create the alert, it waits for the next crossing.
- IDX alerts arrive about 10 minutes late, like the prices.
- Alerts work only while the backend runs. They stop when the computer sleeps.

## 5. Record your portfolio

1. Open **Portfolio** and fill in **Add a transaction**. For foreign assets the exchange rate of that day is filled in for you; replace it if your broker used another.
2. To enter many at once, use **Import CSV** with this format. Leave `usd_idr` empty for Indonesian stocks:

   ```csv
   date,symbol,side,quantity,price,currency,fee,usd_idr
   2026-01-05,BBRI,buy,500,3800,IDR,2850,
   2026-02-10,BTC,buy,0.01,1500000000,IDR,0,16800
   2026-03-02,XAU,buy,10,2400000,IDR,0,16750
   ```

   Quantities are shares (not lots), coins, or grams of gold. Prices are per share, coin, or gram, without thousands separators. Dollar assets accept `IDR` or their own currency: `USDT` for crypto, `USD` for US stocks and gold.
3. Use **Export CSV** now and then to keep a copy.

## 6. Choose your assets

1. On the dashboard, choose **Add or remove assets**.
2. Search by name or ticker, such as `Telkom`, `AAPL`, or `Cardano`, and press **Add**.
3. The price appears within seconds, and the chart usually within a minute. News can take a few minutes.

You can track up to 30 assets. Removing one also deletes its alerts, but keeps its price history in case you add it again. An asset with transactions in your portfolio cannot be removed, and neither can gold, because it supplies the exchange rate.

## 7. Event reminders

Once Telegram is connected, reminders for rate decisions, dividends, and earnings arrive by themselves. No free source lists Indonesian dividends in advance, so add new ones under **Coming up** on the stock's page as soon as they are announced. Enter the ex-date, not the cum date.

## 8. Daily AI summary

Optional, and the only part that costs money: about $2 a month, and never more than the limit you set.

1. Sign in to the [Claude Console](https://platform.claude.com) and add a little credit. This account is separate from a Claude subscription.
2. Under **API keys**, create a key for this app only.
3. Put it in `.env` for option A, or `backend/.env` for option B:

   ```sh
   ANTHROPIC_API_KEY=sk-ant-example
   SUMMARY_MONTHLY_LIMIT_USD=5
   ```
4. Restart, as in step 7 under [Connect Telegram](#3-connect-telegram).

The first brief appears at the top of the dashboard about three minutes after a restart, if it is past 07:15 in Jakarta. After that there is one each morning while the backend runs. If you run both options with a key, each writes its own brief and has its own limit.

For a second safety net, also set a spending limit in the Console. Treat the key like a password. Only public headlines, price changes, and event dates are sent, never your portfolio.

During the first week, compare each brief with the headlines it links to.

## 9. Settings

| Variable | File | Meaning |
|---|---|---|
| `OWNER_DB_PASSWORD`, `APP_DB_PASSWORD` | `.env` | Database passwords for Docker |
| `WEB_ADDR` | `.env` | Address the page is published on |
| `DATABASE_URL`, `REDIS_URL` | `backend/.env` | Database and cache |
| `BIND_ADDR`, `CORS_ORIGIN` | `backend/.env` | Backend address, and the frontend's address |
| `PERSONAL_FEATURES` | Both | `true` switches on alerts, the portfolio, and changes to the watchlist |
| `WEB_ORIGINS` | Both | Every address you open the page at, separated by commas |
| `TELEGRAM_BOT_TOKEN`, `TELEGRAM_CHAT_ID` | Both | Set both or neither |
| `ANTHROPIC_API_KEY` | Both | Switches on the daily AI summary |
| `SUMMARY_MONTHLY_LIMIT_USD` | Both | The most the summary may cost in a calendar month. `5` unless set |

## 10. Problems

| Problem | Cause and fix |
|---|---|
| No **Portfolio** or **Alerts** link in the header | `PERSONAL_FEATURES` is not `true`, or the backend was not restarted |
| "open this page at an address listed in WEB_ORIGINS" | Add the exact address from your browser, including `http://` and the port, to `WEB_ORIGINS` |
| The backend stops with "set both TELEGRAM_BOT_TOKEN and TELEGRAM_CHAT_ID, or neither" | Fill in the missing one |
| The test message fails | Recheck both values, and send your bot a message first |
| `telegram-chat-id.sh` finds no messages | Send the bot a new message. Telegram keeps them for 24 hours |
| "Port 5173 is already in use" or "Address already in use" | The service already runs in another terminal. Stop it there |
| "Cannot connect to the Docker daemon" | Start Docker Desktop |
| No morning brief | It is before 07:15 in Jakarta, the key is missing, or a limit was reached. Look for "daily summary" in the backend log |
| Prices load but charts are empty | History is still downloading. Wait a minute and reload |
