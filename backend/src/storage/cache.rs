//! Redis cache. Every operation is best effort: when Redis is down the app
//! keeps running from memory and Postgres.

use std::time::Duration;

use redis::{
    AsyncCommands, Client,
    aio::{ConnectionManager, ConnectionManagerConfig},
};
use tracing::debug;

use crate::domain::quote::Quote;

#[derive(Clone)]
pub struct Cache {
    connection: ConnectionManager,
}

impl Cache {
    /// Connects lazily, so an unreachable Redis does not block startup.
    pub fn new(url: &str) -> redis::RedisResult<Self> {
        let config = ConnectionManagerConfig::new()
            .set_number_of_retries(1)
            .set_max_delay(Duration::from_secs(1))
            .set_connection_timeout(Some(Duration::from_secs(1)))
            .set_response_timeout(Some(Duration::from_secs(1)));
        let connection = ConnectionManager::new_lazy_with_config(Client::open(url)?, config)?;
        Ok(Self { connection })
    }

    pub async fn ping(&self) -> bool {
        let mut connection = self.connection.clone();
        redis::cmd("PING").query_async::<String>(&mut connection).await.is_ok()
    }

    pub async fn save_quote(&self, quote: &Quote) {
        if let Ok(json) = serde_json::to_string(quote) {
            self.set(&quote_key(&quote.symbol), &json, None).await;
        }
    }

    pub async fn load_quote(&self, symbol: &str) -> Option<Quote> {
        serde_json::from_str(&self.get(&quote_key(symbol)).await?).ok()
    }

    pub async fn get(&self, key: &str) -> Option<String> {
        let mut connection = self.connection.clone();
        match connection.get(key).await {
            Ok(value) => value,
            Err(error) => {
                debug!(%error, key, "cache read failed");
                None
            }
        }
    }

    pub async fn forget(&self, key: &str) {
        let mut connection = self.connection.clone();
        let result: redis::RedisResult<()> = connection.del(key).await;
        if let Err(error) = result {
            debug!(%error, key, "cache delete failed");
        }
    }

    pub async fn set(&self, key: &str, value: &str, ttl: Option<Duration>) {
        let mut connection = self.connection.clone();
        let result: redis::RedisResult<()> = match ttl {
            Some(ttl) => connection.set_ex(key, value, ttl.as_secs()).await,
            None => connection.set(key, value).await,
        };
        if let Err(error) = result {
            debug!(%error, key, "cache write failed");
        }
    }
}

fn quote_key(symbol: &str) -> String {
    format!("quote:{symbol}")
}
