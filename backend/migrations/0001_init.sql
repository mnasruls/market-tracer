CREATE TABLE instruments (
    symbol          TEXT PRIMARY KEY CHECK (symbol ~ '^[A-Z0-9]{1,12}$'),
    name            TEXT NOT NULL,
    asset_class     TEXT NOT NULL CHECK (asset_class IN ('id_bank', 'us_stock', 'crypto', 'gold')),
    market          TEXT NOT NULL CHECK (market IN ('idx', 'nasdaq', 'crypto', 'gold')),
    currency        TEXT NOT NULL,
    unit            TEXT NOT NULL,
    price_decimals  SMALLINT NOT NULL CHECK (price_decimals BETWEEN 0 AND 8),
    quote_source    TEXT NOT NULL CHECK (quote_source IN ('binance', 'yahoo', 'gold_api')),
    quote_symbol    TEXT NOT NULL,
    history_source  TEXT NOT NULL CHECK (history_source IN ('binance', 'yahoo')),
    history_symbol  TEXT NOT NULL,
    history_basis   TEXT NOT NULL CHECK (history_basis IN ('spot', 'futures')),
    sort_order      INTEGER NOT NULL,
    active          BOOLEAN NOT NULL DEFAULT TRUE
);

-- "5m" rows are pruned by the history service; "1d" rows are kept.
CREATE TABLE candles (
    symbol      TEXT NOT NULL REFERENCES instruments (symbol),
    interval    TEXT NOT NULL CHECK (interval IN ('5m', '1d')),
    open_time   TIMESTAMPTZ NOT NULL,
    open        NUMERIC NOT NULL CHECK (open > 0),
    high        NUMERIC NOT NULL CHECK (high > 0),
    low         NUMERIC NOT NULL CHECK (low > 0),
    close       NUMERIC NOT NULL CHECK (close > 0),
    volume      NUMERIC NOT NULL CHECK (volume >= 0),
    source      TEXT NOT NULL,
    PRIMARY KEY (symbol, interval, open_time)
);

INSERT INTO instruments
    (symbol, name, asset_class, market, currency, unit, price_decimals,
     quote_source, quote_symbol, history_source, history_symbol, history_basis, sort_order)
VALUES
    ('BBRI', 'Bank Rakyat Indonesia', 'id_bank',  'idx',    'IDR',  'share', 0, 'yahoo',    'BBRI.JK',  'yahoo',   'BBRI.JK',  'spot',    10),
    ('BBCA', 'Bank Central Asia',     'id_bank',  'idx',    'IDR',  'share', 0, 'yahoo',    'BBCA.JK',  'yahoo',   'BBCA.JK',  'spot',    20),
    ('BBNI', 'Bank Negara Indonesia', 'id_bank',  'idx',    'IDR',  'share', 0, 'yahoo',    'BBNI.JK',  'yahoo',   'BBNI.JK',  'spot',    30),
    ('BMRI', 'Bank Mandiri',          'id_bank',  'idx',    'IDR',  'share', 0, 'yahoo',    'BMRI.JK',  'yahoo',   'BMRI.JK',  'spot',    40),
    ('NVDA', 'Nvidia',                'us_stock', 'nasdaq', 'USD',  'share', 2, 'yahoo',    'NVDA',     'yahoo',   'NVDA',     'spot',    50),
    ('BTC',  'Bitcoin',               'crypto',   'crypto', 'USDT', 'coin',  2, 'binance',  'BTCUSDT',  'binance', 'BTCUSDT',  'spot',    60),
    ('ETH',  'Ethereum',              'crypto',   'crypto', 'USDT', 'coin',  2, 'binance',  'ETHUSDT',  'binance', 'ETHUSDT',  'spot',    70),
    ('SOL',  'Solana',                'crypto',   'crypto', 'USDT', 'coin',  2, 'binance',  'SOLUSDT',  'binance', 'SOLUSDT',  'spot',    80),
    ('HYPE', 'Hyperliquid',           'crypto',   'crypto', 'USDT', 'coin',  2, 'binance',  'HYPEUSDT', 'binance', 'HYPEUSDT', 'spot',    90),
    ('XAU',  'Gold',                  'gold',     'gold',   'USD',  'oz',    2, 'gold_api', 'XAU',      'yahoo',   'GC=F',     'futures', 100);
