-- The owner can add assets, so symbols and classes are wider than the seed data.
-- A hyphen appears in share classes (BRK-B) and in tickers that exist twice
-- (SUI is a coin and a US stock, so the second one added gets a suffix).
ALTER TABLE instruments DROP CONSTRAINT instruments_symbol_check;
ALTER TABLE instruments ADD CONSTRAINT instruments_symbol_check
    CHECK (symbol ~ '^[A-Z0-9]+(-[A-Z0-9]+)*$' AND length(symbol) <= 40);
ALTER TABLE instruments DROP CONSTRAINT instruments_asset_class_check;
ALTER TABLE instruments ADD CONSTRAINT instruments_asset_class_check
    CHECK (asset_class IN ('id_bank', 'id_stock', 'us_stock', 'crypto', 'gold'));

CREATE UNIQUE INDEX instruments_quote ON instruments (quote_source, quote_symbol);
