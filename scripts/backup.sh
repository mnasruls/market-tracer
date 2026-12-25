#!/bin/sh
# Dumps the production database to backups/ and keeps the newest 14 files.
set -eu
umask 077
cd "$(dirname "$0")/.."
mkdir -p backups
file="backups/market-tracer-$(date -u +%Y%m%dT%H%M%SZ).dump"
# Written under another name first, so a failed dump never looks complete.
docker compose exec -T postgres \
    pg_dump -U market_owner -d market_tracer --format=custom > "$file.partial"
mv "$file.partial" "$file"
find backups -name 'market-tracer-*.dump' | sort -r | tail -n +15 | while read -r old; do
    rm -- "$old"
done
echo "Saved $file"
