CREATE TABLE events (
    id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kind        TEXT NOT NULL CHECK (kind IN ('fed', 'bank_indonesia', 'dividend', 'earnings')),
    -- Null for events that concern whole markets.
    symbol      TEXT REFERENCES instruments (symbol),
    -- The date where the event takes place. For dividends, the ex-date.
    event_date  DATE NOT NULL,
    -- Dividend per share, in the asset's currency.
    amount      NUMERIC CHECK (amount > 0),
    confirmed   BOOLEAN NOT NULL,
    source      TEXT NOT NULL,
    url         TEXT,
    -- Who maintains the row: the Fed or Yahoo sync, our own file, or the owner.
    origin      TEXT NOT NULL CHECK (origin IN ('fed', 'yahoo', 'file', 'owner')),
    reminded_at TIMESTAMPTZ,
    CHECK ((symbol IS NULL) = (kind IN ('fed', 'bank_indonesia')))
);

CREATE UNIQUE INDEX events_once ON events (kind, (COALESCE(symbol, '')), event_date);
CREATE INDEX events_date ON events (event_date);

-- Reminders use the same delivery queue as alerts, and may concern no asset.
ALTER TABLE alert_events ALTER COLUMN symbol DROP NOT NULL;
