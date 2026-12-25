//! Google News RSS. Its terms allow personal, non-commercial feed readers
//! only, so replace this source before any public release.

use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::Deserialize;

use super::{ProviderError, http::fetch_text};
use crate::domain::news::Article;

const SEARCH_URL: &str = "https://news.google.com/rss/search";
const MAX_TITLE_CHARS: usize = 300;

#[derive(Deserialize)]
struct Rss {
    channel: Channel,
}

#[derive(Deserialize)]
struct Channel {
    #[serde(default, rename = "item")]
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    title: String,
    link: String,
    pub_date: String,
    source: Publisher,
}

#[derive(Deserialize)]
struct Publisher {
    #[serde(rename = "$text")]
    name: String,
}

pub async fn search(
    client: &Client,
    query: &str,
    language: &str,
    days: u32,
) -> Result<Vec<Article>, ProviderError> {
    let (hl, gl, ceid) =
        if language == "id" { ("id", "ID", "ID:id") } else { ("en-US", "US", "US:en") };
    let q = format!("{query} when:{days}d");
    let request =
        client.get(SEARCH_URL).query(&[("q", q.as_str()), ("hl", hl), ("gl", gl), ("ceid", ceid)]);
    parse(&fetch_text(request).await?)
}

fn parse(xml: &str) -> Result<Vec<Article>, ProviderError> {
    let rss: Rss = quick_xml::de::from_str(xml)
        .map_err(|_| ProviderError::Data("news feed is not valid RSS"))?;
    Ok(rss.channel.items.into_iter().filter_map(article).collect())
}

/// Skips items that are malformed or whose link is not plain HTTPS.
fn article(item: Item) -> Option<Article> {
    let published_at = DateTime::parse_from_rfc2822(&item.pub_date).ok()?.to_utc();
    if !item.link.starts_with("https://") || published_at > Utc::now() {
        return None;
    }
    // Google appends the publisher to every headline.
    let suffix = format!(" - {}", item.source.name);
    let title = item.title.strip_suffix(&suffix).unwrap_or(&item.title).trim();
    (!title.is_empty() && title.chars().count() <= MAX_TITLE_CHARS).then(|| Article {
        title: title.to_owned(),
        url: item.link,
        publisher: item.source.name,
        published_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_real_feed() {
        let articles = parse(include_str!("../../tests/fixtures/google_news.xml")).unwrap();
        assert_eq!(articles.len(), 3);
        for article in &articles {
            assert!(!article.title.ends_with(&article.publisher), "{}", article.title);
            assert!(!article.title.contains("&amp;"));
        }
    }

    #[test]
    fn skips_unsafe_links_and_bad_dates() {
        let item = |link: &str, date: &str| {
            format!(
                "<item><title>A - P</title><link>{link}</link><pubDate>{date}</pubDate>\
                 <source url=\"https://p.example\">P</source></item>"
            )
        };
        let good = "Wed, 23 Dec 2026 08:00:00 GMT";
        let xml = format!(
            "<rss><channel>{}{}{}</channel></rss>",
            item("javascript:alert(1)", good),
            item("https://p.example/1", "yesterday"),
            item("https://p.example/2", good),
        );
        let articles = parse(&xml).unwrap();
        assert_eq!(articles.len(), 1);
        assert_eq!(articles[0].url, "https://p.example/2");
        assert_eq!(articles[0].title, "A");
    }

    #[test]
    fn accepts_an_empty_feed_and_rejects_other_pages() {
        assert!(parse("<rss><channel><title>x</title></channel></rss>").unwrap().is_empty());
        assert!(parse("<html><body>Sorry</body></html>").is_err());
    }
}
