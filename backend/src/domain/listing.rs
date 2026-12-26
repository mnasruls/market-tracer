//! Turns an entry from a source's directory into an asset we can track.

use super::{instrument::Instrument, market::Market, news::title_key};

/// Yahoo cuts short names off at this length.
const SHORT_NAME_LIMIT: usize = 31;
const MAX_NAME_CHARS: usize = 60;
/// Tickers shorter than this are too common in headlines.
const MIN_TICKER_IN_NEWS: usize = 3;

/// One entry as Yahoo describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// Yahoo's own symbol, such as `TLKM.JK` or `SUI20947-USD`.
    pub id: String,
    pub exchange: String,
    pub kind: String,
    pub long_name: Option<String>,
    pub short_name: Option<String>,
}

/// Whether text can be a Yahoo symbol of a supported market. Anything else is
/// refused before it gets near a URL.
pub fn is_listing_id(id: &str) -> bool {
    let ticker = id.strip_suffix(".JK").unwrap_or(id);
    let part = |part: &str| {
        (1..=16).contains(&part.len())
            && part.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    };
    let parts: Vec<&str> = ticker.split('-').collect();
    parts.len() <= 2 && parts.into_iter().all(part)
}

impl Listing {
    /// The market it trades on, or none when we cannot track it.
    pub fn market(&self) -> Option<Market> {
        match (self.exchange.as_str(), self.kind.as_str()) {
            ("JKT", "EQUITY" | "ETF") if self.id.ends_with(".JK") => Some(Market::Idx),
            // Nasdaq, NYSE, NYSE American, NYSE Arca, and Cboe share one timetable.
            ("NMS" | "NGM" | "NCM" | "NYQ" | "ASE" | "PCX" | "BTS", "EQUITY" | "ETF")
                if !self.id.contains('.') =>
            {
                Some(Market::Nasdaq)
            }
            ("CCC", "CRYPTOCURRENCY") if self.id.ends_with("-USD") => Some(Market::Crypto),
            _ => None,
        }
    }

    /// The ticker people use. Yahoo adds a number to some coins (`SUI20947`),
    /// so for coins `is_coin` decides which reading exists on the exchange.
    pub fn ticker(&self, is_coin: impl Fn(&str) -> bool) -> Option<String> {
        match self.market()? {
            Market::Crypto => {
                let base = self.id.strip_suffix("-USD")?;
                let bare = base.trim_end_matches(|letter: char| letter.is_ascii_digit());
                [base, bare].into_iter().find(|name| is_coin(name)).map(Into::into)
            }
            _ => Some(self.id.strip_suffix(".JK").unwrap_or(&self.id).into()),
        }
    }

    /// A name without legal forms, such as "Telkom Indonesia".
    pub fn name(&self) -> String {
        let long = self.long_name.as_deref().map(clean).unwrap_or_default();
        let short = self
            .short_name
            .as_deref()
            .filter(|name| name.len() < SHORT_NAME_LIMIT || name.contains("Tbk"))
            .map(clean)
            .unwrap_or_default();
        // Formal Indonesian names can differ from the one everybody uses.
        let prefer_short =
            self.exchange == "JKT" && short.contains(' ') && short.len() < long.len();
        let name = if long.is_empty() || prefer_short { short } else { long };
        if name.is_empty() { self.id.clone() } else { name }
    }

    /// Everything needed to track it, except for coins the pair and decimals
    /// that only the exchange knows.
    pub fn instrument(&self, ticker: &str, price_decimals: i16) -> Option<Instrument> {
        let market = self.market()?;
        let name = self.name();
        let (asset_class, currency, unit, language) = match market {
            Market::Idx if name.starts_with("Bank ") => ("id_bank", "IDR", "share", "id"),
            Market::Idx => ("id_stock", "IDR", "share", "id"),
            Market::Nasdaq => ("us_stock", "USD", "share", "en"),
            Market::Crypto => ("crypto", "USDT", "coin", "en"),
            Market::Gold => return None,
        };
        let (source, source_symbol) = match market {
            Market::Crypto => ("binance", format!("{ticker}USDT")),
            _ => ("yahoo", self.id.clone()),
        };
        let brand = brand(&name);
        let news_query = match market {
            Market::Crypto => format!("\"{brand}\" crypto"),
            _ => format!("\"{ticker}\" OR \"{brand}\""),
        };
        let mut news_keywords = vec![title_key(brand)];
        if ticker.len() >= MIN_TICKER_IN_NEWS {
            // Capitals make the match case-sensitive, see `news::topics`.
            news_keywords.push(ticker.replace('-', " "));
        }
        Some(Instrument {
            symbol: ticker.into(),
            asset_class: asset_class.into(),
            market,
            currency: currency.into(),
            unit: unit.into(),
            price_decimals,
            quote_source: source.into(),
            quote_symbol: source_symbol.clone(),
            history_source: source.into(),
            history_symbol: source_symbol,
            history_basis: "spot".into(),
            news_language: language.into(),
            news_query,
            news_keywords,
            name,
        })
    }
}

/// Added to a ticker that another asset already uses.
pub fn suffix(market: Market) -> &'static str {
    match market {
        Market::Idx => "ID",
        Market::Nasdaq => "US",
        Market::Crypto => "COIN",
        Market::Gold => "GOLD",
    }
}

/// Removes legal forms and any character that means something in a search.
fn clean(name: &str) -> String {
    const FORMS: &[&str] = &[
        "pt",
        "tbk",
        "persero",
        "perusahaan",
        "perseroan",
        "inc",
        "incorporated",
        "corp",
        "corporation",
        "company",
        "co",
        "ltd",
        "limited",
        "plc",
        "usd",
        "the",
    ];
    let name: String = name
        .chars()
        .map(
            |letter| {
                if letter.is_alphanumeric() || "&.-'".contains(letter) { letter } else { ' ' }
            },
        )
        .collect();
    let bare = |word: &str| word.trim_matches('.').to_lowercase();
    let mut words: Vec<&str> = name.split_whitespace().collect();
    while words.last().is_some_and(|word| FORMS.contains(&bare(word).as_str()) || *word == "&") {
        words.pop();
    }
    let first = words.iter().position(|word| !FORMS.contains(&bare(word).as_str()));
    let words = words.get(first.unwrap_or(words.len())..).unwrap_or_default();
    // Cuts between words, so the name stays readable.
    let mut kept = String::new();
    for word in words {
        if kept.chars().count() + word.chars().count() >= MAX_NAME_CHARS {
            break;
        }
        if !kept.is_empty() {
            kept.push(' ');
        }
        kept.push_str(word);
    }
    kept
}

/// What headlines call it: "Meta" rather than "Meta Platforms".
fn brand(name: &str) -> &str {
    const ENDINGS: &[&str] =
        &[" Platforms", " Holdings", " Technologies", " Technology", " Global", ".com"];
    ENDINGS
        .iter()
        .find_map(|ending| name.strip_suffix(ending))
        .filter(|brand| brand.len() >= 4)
        .unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(id: &str, exchange: &str, kind: &str, long: &str, short: &str) -> Listing {
        Listing {
            id: id.into(),
            exchange: exchange.into(),
            kind: kind.into(),
            long_name: Some(long.into()),
            short_name: Some(short.into()),
        }
    }

    fn telkom() -> Listing {
        listing(
            "TLKM.JK",
            "JKT",
            "EQUITY",
            "Perusahaan Perseroan (Persero) PT Telekomunikasi Indonesia Tbk",
            "Telkom Indonesia (Persero) Tbk.",
        )
    }

    #[test]
    fn only_plain_symbols_are_accepted() {
        for good in ["TLKM.JK", "AAPL", "BRK-B", "SUI20947-USD", "F"] {
            assert!(is_listing_id(good), "{good}");
        }
        for bad in
            ["", "aapl", "../x", "A?b", "A B", "GC=F", "^GSPC", "AAPL.TO", "A-B-C", "A-", ".JK"]
        {
            assert!(!is_listing_id(bad), "{bad}");
        }
    }

    #[test]
    fn supports_three_markets_and_nothing_else() {
        let market = |id, exchange, kind| listing(id, exchange, kind, "", "").market();
        assert_eq!(market("TLKM.JK", "JKT", "EQUITY"), Some(Market::Idx));
        assert_eq!(market("KO", "NYQ", "EQUITY"), Some(Market::Nasdaq));
        assert_eq!(market("SPY", "PCX", "ETF"), Some(Market::Nasdaq));
        assert_eq!(market("ADA-USD", "CCC", "CRYPTOCURRENCY"), Some(Market::Crypto));
        assert_eq!(market("ADA-EUR", "CCC", "CRYPTOCURRENCY"), None);
        assert_eq!(market("BKRKY", "PNK", "EQUITY"), None, "over the counter");
        assert_eq!(market("SUI=F", "CME", "FUTURE"), None);
    }

    #[test]
    fn coin_tickers_lose_the_number_only_when_needed() {
        let coin = |id| listing(id, "CCC", "CRYPTOCURRENCY", "Sui USD", "Sui USD");
        let known = |name: &str| ["SUI", "C98"].contains(&name);
        assert_eq!(coin("SUI20947-USD").ticker(known).as_deref(), Some("SUI"));
        assert_eq!(coin("C98-USD").ticker(known).as_deref(), Some("C98"));
        assert_eq!(coin("PURPE-USD").ticker(known), None);
    }

    #[test]
    fn names_lose_their_legal_forms() {
        assert_eq!(telkom().name(), "Telkom Indonesia");
        let us = |long| listing("X", "NYQ", "EQUITY", long, "").name();
        assert_eq!(us("The Coca-Cola Company"), "Coca-Cola");
        assert_eq!(us("Apple Inc."), "Apple");
        assert_eq!(us("Sun Communities, Inc."), "Sun Communities");
        assert_eq!(us("Evil\" OR (site:x) Inc."), "Evil OR site x");
        assert_eq!(us("Inc."), "X", "falls back to the symbol");
        assert!(us(&"Long ".repeat(40)).len() <= MAX_NAME_CHARS);
    }

    #[test]
    fn an_indonesian_stock_gets_its_settings() {
        let item = telkom().instrument("TLKM", 0).unwrap();
        assert_eq!((item.asset_class.as_str(), item.currency.as_str()), ("id_stock", "IDR"));
        assert_eq!((item.quote_source.as_str(), item.quote_symbol.as_str()), ("yahoo", "TLKM.JK"));
        assert_eq!(item.news_query, "\"TLKM\" OR \"Telkom Indonesia\"");
        assert_eq!(item.news_keywords, ["telkom indonesia", "TLKM"]);
        let bank = listing("BBTN.JK", "JKT", "EQUITY", "PT Bank Tabungan Negara (Persero) Tbk", "");
        assert_eq!(bank.instrument("BBTN", 0).unwrap().asset_class, "id_bank");
    }

    #[test]
    fn a_coin_uses_its_binance_pair() {
        let coin = listing("SUI20947-USD", "CCC", "CRYPTOCURRENCY", "Sui USD", "Sui USD");
        let item = coin.instrument("SUI", 4).unwrap();
        assert_eq!((item.name.as_str(), item.history_symbol.as_str()), ("Sui", "SUIUSDT"));
        assert_eq!((item.currency.as_str(), item.price_decimals), ("USDT", 4));
    }

    #[test]
    fn searches_news_by_the_brand() {
        let meta = listing("META", "NMS", "EQUITY", "Meta Platforms, Inc.", "");
        let item = meta.instrument("META", 2).unwrap();
        assert_eq!(item.name, "Meta Platforms");
        assert_eq!(item.news_keywords, ["meta", "META"]);
    }
}
