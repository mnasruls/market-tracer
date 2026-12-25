-- What to search for, and words that must appear in a headline.
ALTER TABLE instruments
    ADD COLUMN news_language TEXT NOT NULL DEFAULT 'en' CHECK (news_language IN ('en', 'id')),
    ADD COLUMN news_query    TEXT NOT NULL DEFAULT '',
    ADD COLUMN news_keywords TEXT[] NOT NULL DEFAULT '{}';

UPDATE instruments AS i
SET news_language = v.language, news_query = v.query, news_keywords = v.keywords
FROM (VALUES
    ('BBRI', 'id', '"BBRI" OR "Bank Rakyat Indonesia"', ARRAY['bbri', 'bri', 'bank rakyat indonesia']),
    ('BBCA', 'id', '"BBCA" OR "Bank Central Asia"',     ARRAY['bbca', 'bca', 'bank central asia']),
    ('BBNI', 'id', '"BBNI" OR "Bank Negara Indonesia"', ARRAY['bbni', 'bni', 'bank negara indonesia']),
    ('BMRI', 'id', '"BMRI" OR "Bank Mandiri"',          ARRAY['bmri', 'bank mandiri']),
    ('NVDA', 'en', 'Nvidia',                            ARRAY['nvidia', 'nvda']),
    ('BTC',  'en', 'Bitcoin',                           ARRAY['bitcoin', 'btc']),
    ('ETH',  'en', 'Ethereum',                          ARRAY['ethereum', 'ether', 'eth']),
    ('SOL',  'en', 'Solana',                            ARRAY['solana']),
    ('HYPE', 'en', 'Hyperliquid',                       ARRAY['hyperliquid']),
    ('XAU',  'en', '"gold price" OR "gold prices" OR bullion', ARRAY['gold', 'bullion'])
) AS v (symbol, language, query, keywords)
WHERE i.symbol = v.symbol;

CREATE TABLE news (
    symbol       TEXT NOT NULL REFERENCES instruments (symbol),
    -- Normalized headline, so one story from several feeds is stored once.
    title_key    TEXT NOT NULL,
    title        TEXT NOT NULL,
    url          TEXT NOT NULL CHECK (url LIKE 'https://%'),
    publisher    TEXT NOT NULL,
    topics       TEXT[] NOT NULL,
    published_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (symbol, title_key)
);

CREATE INDEX news_published_at ON news (published_at DESC);
