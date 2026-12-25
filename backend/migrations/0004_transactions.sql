-- Holdings are calculated from these rows and never stored.
CREATE TABLE transactions (
    id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    symbol      TEXT NOT NULL REFERENCES instruments (symbol),
    side        TEXT NOT NULL CHECK (side IN ('buy', 'sell')),
    -- Shares, coins, or grams of gold.
    quantity    NUMERIC NOT NULL CHECK (quantity > 0),
    -- Per share, coin, or gram, in the currency that was paid.
    price       NUMERIC NOT NULL CHECK (price > 0),
    currency    TEXT NOT NULL CHECK (currency IN ('IDR', 'USD', 'USDT')),
    fee         NUMERIC NOT NULL CHECK (fee >= 0),
    -- Rupiah per dollar on the trade date. Null for assets priced in Rupiah.
    usd_idr     NUMERIC CHECK (usd_idr > 0),
    traded_on   DATE NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
