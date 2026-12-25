//! Background jobs that keep the hub supplied with prices.

use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{TimeDelta, Utc};
use futures_util::StreamExt;
use reqwest::Client;
use rust_decimal::Decimal;
use tokio::{
    sync::broadcast::error::RecvError,
    time::{Instant, interval, sleep},
};
use tracing::{info, warn};

use super::{hub::Hub, task::Backoff};
use crate::{
    domain::{candle::Interval, instrument::Instrument, market::Market, quote::Source},
    providers::{ProviderError, binance, gold, hyperliquid, yahoo},
    storage::cache::Cache,
};

const ACTIVE_POLL: Duration = Duration::from_secs(30);
const IDLE_POLL: Duration = Duration::from_secs(15 * 60);
const FALLBACK_POLL: Duration = Duration::from_secs(5);
const FALLBACK_AFTER: TimeDelta = TimeDelta::seconds(20);
const RATE_POLL: Duration = Duration::from_secs(5 * 60);

/// Instruments whose live price comes from the given source.
pub fn quoted_by(instruments: &[Instrument], source: &str) -> Vec<Instrument> {
    instruments.iter().filter(|item| item.quote_source == source).cloned().collect()
}

pub async fn stream_crypto(hub: Arc<Hub>, instruments: Vec<Instrument>) {
    if instruments.is_empty() {
        return std::future::pending().await;
    }
    let symbols: HashMap<String, String> =
        instruments.iter().map(|item| (item.quote_symbol.clone(), item.symbol.clone())).collect();
    let pairs: Vec<String> = symbols.keys().cloned().collect();
    let mut backoff = Backoff::new();
    loop {
        match binance::ticker_stream(&pairs).await {
            Ok(stream) => {
                info!("Binance stream connected");
                let mut stream = std::pin::pin!(stream);
                while let Some(message) = stream.next().await {
                    let quote = message.and_then(|ticker| {
                        let symbol = symbols
                            .get(&ticker.pair)
                            .ok_or(ProviderError::Data("unexpected Binance pair"))?;
                        ticker.quote(symbol, Utc::now())
                    });
                    match quote {
                        Ok(quote) => {
                            hub.publish(quote);
                            backoff.reset();
                        }
                        Err(error) => warn!(%error, "Binance stream error"),
                    }
                }
            }
            Err(error) => warn!(%error, "Binance connection failed"),
        }
        let delay = backoff.next_delay();
        warn!(?delay, "reconnecting to Binance");
        sleep(delay).await;
    }
}

/// Polls Hyperliquid only for symbols Binance has stopped updating.
pub async fn fall_back_crypto(hub: Arc<Hub>, client: Client, instruments: Vec<Instrument>) {
    let mut ticks = interval(FALLBACK_POLL);
    // Give Binance time to connect before judging it.
    sleep(Duration::from_secs(10)).await;
    loop {
        ticks.tick().await;
        let deadline = Utc::now() - FALLBACK_AFTER;
        let missing: Vec<String> = instruments
            .iter()
            .filter(|item| {
                hub.get(&item.symbol).is_none_or(|quote| {
                    quote.source == Source::Hyperliquid || quote.received_at < deadline
                })
            })
            .map(|item| item.symbol.clone())
            .collect();
        if missing.is_empty() {
            continue;
        }
        match hyperliquid::fetch_quotes(&client, &missing).await {
            Ok(quotes) => quotes.into_iter().for_each(|quote| {
                hub.publish(quote);
            }),
            Err(error) => warn!(%error, "Hyperliquid fallback failed"),
        }
    }
}

/// Polls one exchange's stocks, slowly while it is closed.
pub async fn poll_stocks(
    hub: Arc<Hub>,
    client: Client,
    market: Market,
    instruments: Vec<Instrument>,
) {
    let instruments: Vec<Instrument> =
        instruments.into_iter().filter(|item| item.market == market).collect();
    let mut backoff = Backoff::new();
    loop {
        let mut failed = false;
        for item in &instruments {
            let chart =
                yahoo::fetch_chart(&client, &item.quote_symbol, Interval::FiveMinutes, "1d").await;
            match chart.and_then(|chart| chart.quote(item, Utc::now())) {
                Ok(quote) => {
                    hub.publish(quote);
                }
                Err(error) => {
                    failed = true;
                    warn!(%error, symbol = item.symbol, "Yahoo quote failed");
                }
            }
        }
        if failed {
            sleep(ACTIVE_POLL + backoff.next_delay()).await;
        } else {
            backoff.reset();
            wait_for_next_poll(market).await;
        }
    }
}

/// Sleeps the idle period, but wakes as soon as the market becomes active.
async fn wait_for_next_poll(market: Market) {
    let started = Instant::now();
    loop {
        sleep(ACTIVE_POLL).await;
        if market.is_active(Utc::now()) || started.elapsed() >= IDLE_POLL {
            return;
        }
    }
}

pub async fn poll_gold(hub: Arc<Hub>, client: Client, instruments: Vec<Instrument>) {
    let mut ticks = interval(ACTIVE_POLL);
    let mut context = gold::GoldContext::default();
    let mut context_updated: Option<Instant> = None;
    loop {
        ticks.tick().await;
        if context_updated.is_none_or(|at| at.elapsed() >= RATE_POLL) {
            context.usd_idr = usd_idr(&client).await.or(context.usd_idr);
            context_updated = context.usd_idr.map(|_| Instant::now());
        }
        for item in &instruments {
            context.futures_change_pct =
                futures_change(&client, item).await.or(context.futures_change_pct);
            let spot = gold::fetch_spot(&client, &item.quote_symbol).await;
            match spot.and_then(|spot| spot.quote(&item.symbol, context, Utc::now())) {
                Ok(quote) => {
                    hub.publish(quote);
                }
                Err(error) => warn!(%error, "gold quote failed"),
            }
        }
    }
}

async fn usd_idr(client: &Client) -> Option<Decimal> {
    match yahoo::fetch_chart(client, "IDR=X", Interval::Day, "1d").await {
        Ok(chart) => chart.price().filter(|rate| *rate > Decimal::ZERO),
        Err(error) => {
            warn!(%error, "USD/IDR rate failed");
            None
        }
    }
}

async fn futures_change(client: &Client, item: &Instrument) -> Option<Decimal> {
    match yahoo::fetch_chart(client, &item.history_symbol, Interval::Day, "1d").await {
        Ok(chart) => chart.change_pct(),
        Err(error) => {
            warn!(%error, "gold futures change failed");
            None
        }
    }
}

/// Loads the last known prices so a restart does not show an empty page.
pub async fn restore_quotes(hub: &Hub, cache: &Cache, instruments: &[Instrument]) {
    for item in instruments {
        if let Some(quote) = cache.load_quote(&item.symbol).await {
            hub.publish(quote);
        }
    }
}

pub async fn save_quotes(hub: Arc<Hub>, cache: Cache) {
    let mut updates = hub.subscribe();
    loop {
        match updates.recv().await {
            Ok(view) => cache.save_quote(&view.quote).await,
            // Newer prices follow, so skipped ones do not matter.
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return,
        }
    }
}

pub async fn watch_statuses(hub: Arc<Hub>) {
    let mut ticks = interval(Duration::from_secs(5));
    loop {
        ticks.tick().await;
        hub.refresh_statuses();
    }
}
