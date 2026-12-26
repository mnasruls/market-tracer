//! Decides which headlines matter for a price, using plain word matching.
//!
//! A topic says what a story is about, never whether it is good or bad news.

use chrono::{DateTime, Utc};

#[derive(Debug, Clone, PartialEq)]
pub struct Article {
    pub title: String,
    pub url: String,
    pub publisher: String,
    pub published_at: DateTime<Utc>,
}

/// Topic names with trigger words in English and Indonesian.
const TOPICS: &[(&str, &[&str])] = &[
    ("quantum", &["quantum"]),
    (
        "security",
        &[
            "hack",
            "hacks",
            "hacked",
            "hacker",
            "hackers",
            "exploit",
            "exploited",
            "breach",
            "vulnerability",
            "stolen",
            "outage",
            "peretas",
            "peretasan",
            "diretas",
            "kebocoran data",
        ],
    ),
    (
        "regulation",
        &[
            "sec",
            "regulation",
            "regulations",
            "regulator",
            "regulators",
            "regulatory",
            "lawsuit",
            "lawsuits",
            "sues",
            "antitrust",
            "ban",
            "bans",
            "banned",
            "export controls",
            "senate",
            "congress",
            "court",
            "ojk",
            "regulasi",
            "gugatan",
            "kpk",
            "korupsi",
            "pajak",
        ],
    ),
    (
        "rates",
        &[
            "fed",
            "federal reserve",
            "interest rate",
            "interest rates",
            "rate hike",
            "rate hikes",
            "rate cut",
            "rate cuts",
            "inflation",
            "treasury yields",
            "dollar",
            "bi rate",
            "suku bunga",
            "inflasi",
            "rupiah",
            "bank indonesia",
        ],
    ),
    (
        "earnings",
        &[
            "earnings",
            "revenue",
            "profit",
            "profits",
            "guidance",
            "dividend",
            "dividends",
            "laba",
            "dividen",
            "kinerja",
            "pendapatan",
            "kredit",
            "npl",
        ],
    ),
    (
        "flows",
        &[
            "etf",
            "etfs",
            "inflows",
            "outflows",
            "whale",
            "whales",
            "liquidation",
            "liquidations",
            "institutional",
            "stake",
            "central bank",
            "central banks",
            "buyback",
            "net buy",
            "net sell",
            "investor asing",
            "dana asing",
            "asing",
        ],
    ),
    (
        "geopolitics",
        &[
            "war",
            "tariff",
            "tariffs",
            "sanctions",
            "geopolitical",
            "ceasefire",
            "china",
            "iran",
            "russia",
            "perang",
            "tarif",
            "geopolitik",
        ],
    ),
    (
        "technology",
        &[
            "upgrade",
            "fork",
            "halving",
            "mainnet",
            "chip",
            "chips",
            "data center",
            "data centers",
            "token unlock",
            "roadmap",
        ],
    ),
];

/// Quote pages and calculators that search results mix in with articles.
const NOT_ARTICLES: &[&str] = &[
    "live price",
    "price history",
    "market cap",
    "price usd",
    "to usd",
    "stock quote",
    "harga hari ini",
];

/// Words separated and surrounded by single spaces.
fn words(text: &str) -> String {
    let words: Vec<&str> = text
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    format!(" {} ", words.join(" "))
}

fn normalize(text: &str) -> String {
    words(text).to_lowercase()
}

fn mentions(normalized: &str, phrase: &str) -> bool {
    normalized.contains(&format!(" {phrase} "))
}

/// Identifies the same headline across feeds.
pub fn title_key(title: &str) -> String {
    normalize(title).trim().to_owned()
}

/// Topics of a relevant headline. Empty when it should be ignored.
///
/// Keywords ignore case, except those with capitals. Those are tickers, and
/// many of them are also ordinary words: BUKA means "open" in Indonesian.
pub fn topics(title: &str, keywords: &[String]) -> Vec<&'static str> {
    let text = normalize(title);
    let exact = words(title);
    let about_asset = keywords.iter().any(|keyword| {
        let is_ticker = keyword.contains(char::is_uppercase);
        mentions(if is_ticker { &exact } else { &text }, keyword)
    });
    if !about_asset || NOT_ARTICLES.iter().any(|phrase| mentions(&text, phrase)) {
        return Vec::new();
    }
    TOPICS
        .iter()
        .filter(|(_, words)| words.iter().any(|word| mentions(&text, word)))
        .map(|(topic, _)| *topic)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bitcoin(title: &str) -> Vec<&'static str> {
        topics(title, &["bitcoin".into(), "btc".into()])
    }

    #[test]
    fn finds_price_moving_topics() {
        assert_eq!(
            bitcoin("Bitcoin faces a race against time to prepare for quantum threat"),
            ["quantum"]
        );
        assert_eq!(
            bitcoin("Bitcoin's cycle faces a test as rate hikes, quantum concerns grow"),
            ["quantum", "rates"]
        );
        let bri = ["bbri".into(), "bri".into()];
        assert_eq!(
            topics("BRI Bagikan Dividen, Asing Borong Saham BBRI", &bri),
            ["earnings", "flows"]
        );
    }

    #[test]
    fn ignores_unrelated_headlines_and_quote_pages() {
        assert!(bitcoin("Ethereum validators hit by hack").is_empty(), "another asset");
        assert!(bitcoin("Bitcoin went mainstream").is_empty(), "no topic");
        assert!(bitcoin("Bitcoin ETF Live Price, News, Chart").is_empty(), "quote page");
    }

    #[test]
    fn matches_whole_words_only() {
        assert!(bitcoin("Bitcoin second banner in a warm federation").is_empty());
    }

    #[test]
    fn tickers_match_only_in_capitals() {
        let bukalapak = ["bukalapak".into(), "BUKA".into()];
        assert_eq!(topics("Laba BUKA naik", &bukalapak), ["earnings"]);
        assert!(topics("Bank buka cabang, laba naik", &bukalapak).is_empty());
    }

    #[test]
    fn title_key_ignores_case_and_punctuation() {
        assert_eq!(title_key("Bitcoin: Up 5%!"), title_key("bitcoin up 5"));
    }
}
