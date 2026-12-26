use std::{
    collections::HashMap,
    sync::{Arc, PoisonError, RwLock},
};

use chrono::Utc;
use serde::Serialize;
use tokio::sync::broadcast;

use crate::domain::quote::{Quote, Status};

/// A quote plus its freshness at the moment it was read.
#[derive(Debug, Clone, Serialize)]
pub struct QuoteView {
    #[serde(flatten)]
    pub quote: Arc<Quote>,
    pub status: Status,
}

struct Entry {
    quote: Arc<Quote>,
    announced: Status,
}

/// Latest price of every instrument, and the fan-out to connected browsers.
pub struct Hub {
    latest: RwLock<HashMap<String, Entry>>,
    updates: broadcast::Sender<QuoteView>,
}

impl Hub {
    pub fn new() -> Self {
        Self { latest: RwLock::default(), updates: broadcast::channel(256).0 }
    }

    /// Stores and announces a quote. Returns false when it is invalid or older
    /// than what the same source already sent.
    pub fn publish(&self, quote: Quote) -> bool {
        if !quote.is_valid() {
            return false;
        }
        let status = quote.status(Utc::now());
        let quote = Arc::new(quote);
        {
            let mut latest = self.latest.write().unwrap_or_else(PoisonError::into_inner);
            if let Some(current) = latest.get(&quote.symbol)
                && current.quote.source == quote.source
                && current.quote.as_of > quote.as_of
            {
                return false;
            }
            let entry = Entry { quote: quote.clone(), announced: status };
            latest.insert(quote.symbol.clone(), entry);
        }
        // An error only means nobody is listening.
        let _ = self.updates.send(QuoteView { quote, status });
        true
    }

    /// Forgets an asset that is no longer tracked.
    pub fn remove(&self, symbol: &str) {
        self.latest.write().unwrap_or_else(PoisonError::into_inner).remove(symbol);
    }

    /// Announces quotes whose status changed without a new price, such as when
    /// a market closes or a source goes silent.
    pub fn refresh_statuses(&self) {
        let now = Utc::now();
        let mut latest = self.latest.write().unwrap_or_else(PoisonError::into_inner);
        for entry in latest.values_mut() {
            let status = entry.quote.status(now);
            if status != entry.announced {
                entry.announced = status;
                let _ = self.updates.send(QuoteView { quote: entry.quote.clone(), status });
            }
        }
    }

    pub fn get(&self, symbol: &str) -> Option<Arc<Quote>> {
        let latest = self.latest.read().unwrap_or_else(PoisonError::into_inner);
        latest.get(symbol).map(|entry| entry.quote.clone())
    }

    pub fn snapshot(&self) -> Vec<QuoteView> {
        let now = Utc::now();
        let latest = self.latest.read().unwrap_or_else(PoisonError::into_inner);
        let mut quotes: Vec<QuoteView> = latest
            .values()
            .map(|entry| QuoteView { quote: entry.quote.clone(), status: entry.quote.status(now) })
            .collect();
        quotes.sort_by(|a, b| a.quote.symbol.cmp(&b.quote.symbol));
        quotes
    }

    pub fn subscribe(&self) -> broadcast::Receiver<QuoteView> {
        self.updates.subscribe()
    }
}

impl Default for Hub {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use rust_decimal::Decimal;

    use super::*;
    use crate::domain::{
        market::Market,
        quote::{Source, tests::sample},
    };

    fn btc(price: i64, seconds_ago: i64) -> Quote {
        let mut quote = sample("BTC", Market::Crypto, false, "2026-12-26T00:00:00Z");
        quote.price = price.into();
        quote.as_of = Utc::now() - TimeDelta::seconds(seconds_ago);
        quote.received_at = quote.as_of;
        quote
    }

    #[test]
    fn publishes_to_subscribers_and_snapshot() {
        let hub = Hub::new();
        let mut updates = hub.subscribe();
        assert!(hub.publish(btc(10, 0)));
        assert_eq!(updates.try_recv().unwrap().quote.price, Decimal::from(10));
        assert_eq!(hub.snapshot().len(), 1);
        assert_eq!(hub.snapshot()[0].status, Status::Live);
    }

    #[test]
    fn rejects_out_of_order_and_invalid_quotes() {
        let hub = Hub::new();
        assert!(hub.publish(btc(10, 0)));
        assert!(!hub.publish(btc(9, 30)));
        assert!(!hub.publish(btc(0, 0)));
        assert_eq!(hub.get("BTC").unwrap().price, 10.into());
    }

    #[test]
    fn another_source_may_take_over() {
        let hub = Hub::new();
        assert!(hub.publish(btc(10, 0)));
        let mut fallback = btc(11, 5);
        fallback.source = Source::Hyperliquid;
        assert!(hub.publish(fallback));
    }

    #[test]
    fn announces_a_status_change_once() {
        let hub = Hub::new();
        hub.publish(btc(10, 59));
        let mut updates = hub.subscribe();
        hub.refresh_statuses();
        assert!(updates.try_recv().is_err());
        {
            let mut latest = hub.latest.write().unwrap();
            latest.get_mut("BTC").unwrap().quote = Arc::new(btc(10, 90));
        }
        hub.refresh_statuses();
        assert_eq!(updates.try_recv().unwrap().status, Status::Stale);
        hub.refresh_statuses();
        assert!(updates.try_recv().is_err());
    }

    #[test]
    fn view_serializes_flat() {
        let hub = Hub::new();
        hub.publish(btc(10, 0));
        let json = serde_json::to_value(&hub.snapshot()[0]).unwrap();
        assert_eq!(json["symbol"], "BTC");
        assert_eq!(json["price"], "10");
        assert_eq!(json["status"], "live");
    }
}
