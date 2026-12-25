#!/bin/sh
# Restores a dump into a throwaway database and prints row counts.
# Usage: scripts/verify-backup.sh backups/FILE.dump
set -eu
file=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."
psql() { docker compose exec -T postgres psql -v ON_ERROR_STOP=1 -U market_owner "$@"; }
trap 'psql -q -d market_tracer -c "DROP DATABASE IF EXISTS restore_check"' EXIT
psql -q -d market_tracer -c "DROP DATABASE IF EXISTS restore_check"
psql -q -d market_tracer -c "CREATE DATABASE restore_check"
docker compose exec -T postgres pg_restore -U market_owner -d restore_check --exit-on-error < "$file"
psql -d restore_check -c \
    "SELECT (SELECT count(*) FROM instruments) AS instruments, (SELECT count(*) FROM candles) AS candles, (SELECT count(*) FROM transactions) AS transactions, (SELECT count(*) FROM alerts) AS alerts"
