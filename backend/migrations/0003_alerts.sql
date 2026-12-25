CREATE TABLE alerts (
    id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    symbol      TEXT NOT NULL REFERENCES instruments (symbol),
    condition   TEXT NOT NULL CHECK (condition IN ('above', 'below', 'move')),
    -- A price for 'above' and 'below', a percentage for 'move'.
    target      NUMERIC NOT NULL CHECK (target > 0),
    note        TEXT NOT NULL DEFAULT '' CHECK (char_length(note) <= 200),
    paused      BOOLEAN NOT NULL DEFAULT FALSE,
    -- Set while the condition has already been reported. Null means armed.
    disarmed_at TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX alerts_symbol ON alerts (symbol) WHERE NOT paused;

-- Written in the same transaction that disarms an alert, then delivered
-- separately, so a crash cannot lose a message.
CREATE TABLE alert_events (
    id              BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    alert_id        BIGINT REFERENCES alerts (id) ON DELETE SET NULL,
    symbol          TEXT NOT NULL REFERENCES instruments (symbol),
    message         TEXT NOT NULL,
    -- 'skipped' means Telegram was not set up at the time.
    delivery        TEXT NOT NULL CHECK (delivery IN ('pending', 'sent', 'failed', 'skipped')),
    attempts        INTEGER NOT NULL DEFAULT 0,
    next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX alert_events_pending ON alert_events (next_attempt_at) WHERE delivery = 'pending';
