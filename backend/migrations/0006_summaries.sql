-- One summary per day in Jakarta.
CREATE TABLE summaries (
    day        DATE PRIMARY KEY,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    body       JSONB NOT NULL
);

-- Every request to the AI service, for the monthly spending limit. The cost is
-- the highest possible one until the real one is known.
CREATE TABLE summary_calls (
    id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    day        DATE NOT NULL,
    started_at TIMESTAMPTZ NOT NULL,
    cost_usd   NUMERIC NOT NULL CHECK (cost_usd >= 0)
);

CREATE INDEX summary_calls_day ON summary_calls (day);
