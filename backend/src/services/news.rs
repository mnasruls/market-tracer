use std::time::Duration;

use chrono::{TimeDelta, Utc};
use reqwest::Client;
use sqlx::PgPool;
use tokio::time::{interval, sleep};
use tracing::{info, warn};

use crate::{
    domain::{instrument::Instrument, news::topics},
    providers::news as feed,
    storage::news as store,
};

const POLL: Duration = Duration::from_secs(30 * 60);
const PAUSE_BETWEEN_CALLS: Duration = Duration::from_secs(2);
const RETENTION: TimeDelta = TimeDelta::days(60);
/// Slow-burning risks deserve a longer look back than daily news.
const RISK_WORDS: &str = "(quantum OR hack OR lawsuit OR regulation OR ban)";
const RISK_WORDS_GOLD: &str = "(Fed OR inflation OR \"central bank\" OR dollar OR tariff)";
const RISK_WORDS_ID: &str = "(OJK OR \"suku bunga\" OR dividen OR laba OR asing)";

pub async fn run(pool: PgPool, client: Client, instruments: Vec<Instrument>) {
    let mut ticks = interval(POLL);
    loop {
        ticks.tick().await;
        let mut added = 0;
        for item in instruments.iter().filter(|item| !item.news_query.is_empty()) {
            let risk = match (item.asset_class.as_str(), item.news_language.as_str()) {
                ("gold", _) => RISK_WORDS_GOLD,
                (_, "id") => RISK_WORDS_ID,
                _ => RISK_WORDS,
            };
            let searches =
                [(item.news_query.clone(), 3), (format!("({}) {risk}", item.news_query), 30)];
            for (query, days) in searches {
                match feed::search(&client, &query, &item.news_language, days).await {
                    Ok(articles) => {
                        for article in articles {
                            let topics = topics(&article.title, &item.news_keywords);
                            if topics.is_empty() {
                                continue;
                            }
                            match store::save(&pool, &item.symbol, &article, &topics).await {
                                Ok(new) => added += usize::from(new),
                                Err(error) => warn!(%error, "saving news failed"),
                            }
                        }
                    }
                    Err(error) => warn!(%error, symbol = item.symbol, "news search failed"),
                }
                sleep(PAUSE_BETWEEN_CALLS).await;
            }
        }
        info!(added, "news updated");
        if let Err(error) = store::prune(&pool, Utc::now() - RETENTION).await {
            warn!(%error, "pruning news failed");
        }
    }
}
