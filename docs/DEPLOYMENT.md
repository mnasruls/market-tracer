# Deployment

**Status:** the Docker setup has been run on a development machine. It has not been deployed to a server yet.

The app has no login, so anyone who can reach it can use it. Publish it on a private address only. These steps use [Tailscale](https://tailscale.com); WireGuard works the same way.

## First deployment

1. Install Docker on the server, and Tailscale on the server and your own devices.
2. Clone the repository on the server.
3. Create the settings file:

   ```sh
   cp .env.example .env
   chmod 600 .env
   ```

   Set both passwords to separate `openssl rand -hex 24` values. Set `WEB_ADDR` to the server's Tailscale address, for example `100.64.0.5:80`, and `WEB_ORIGINS` to the address you will open, `http://100.64.0.5`. For Telegram alerts, follow [Setup](SETUP.md#3-connect-telegram).
4. Start it:

   ```sh
   docker compose up -d --build --wait
   ```
5. Check that every price arrives. Binance and Yahoo may treat a server's address differently from a home connection:

   ```sh
   curl -s http://TAILSCALE_ADDRESS/api/v1/quotes
   docker compose logs backend | grep -E 'WARN|ERROR'
   ```
6. From a device outside Tailscale, confirm that the server's public address does not answer.

Docker bypasses many host firewalls for published ports, so `WEB_ADDR` is what keeps the app private. Never set it to `0.0.0.0`.

## Update

```sh
./scripts/backup.sh
git pull
docker compose up -d --build --wait
```

## Backups

```sh
./scripts/backup.sh                                  # keeps the newest 14
./scripts/verify-backup.sh backups/FILE.dump         # restores into a throwaway database
```

Backups contain your portfolio, so store them privately and never in Git. The portfolio page can also export its transactions as CSV.

Run the backup daily with cron, and copy `backups/` to another machine. Price history can be downloaded again, except 5-minute candles older than about a month.

## Metrics

`/metrics` is internal. To read it on the server:

```sh
docker compose exec frontend wget -qO- http://backend:8090/metrics
```
