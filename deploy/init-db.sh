#!/bin/sh
# Runs once, when the Postgres volume is first created.
# The app role can read and write rows but cannot change the schema.
set -eu
psql -v ON_ERROR_STOP=1 -v password="$APP_DB_PASSWORD" \
    --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<'SQL'
CREATE ROLE market_app LOGIN PASSWORD :'password';
GRANT USAGE ON SCHEMA public TO market_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO market_app;
SQL
