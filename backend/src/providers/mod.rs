//! Adapters for external market data. Nothing outside this module knows the
//! wire formats, so a source can be replaced without touching the rest.

pub mod binance;
pub mod claude;
pub mod fed;
pub mod gold;
pub mod http;
pub mod hyperliquid;
pub mod news;
pub mod telegram;
pub mod yahoo;
pub mod yahoo_search;

use rust_decimal::{Decimal, prelude::FromPrimitive};

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("websocket failed: {0}")]
    WebSocket(#[from] Box<tokio_tungstenite::tungstenite::Error>),
    #[error("unexpected status {0}")]
    Status(u16),
    #[error("response larger than {0} bytes")]
    TooLarge(usize),
    #[error("invalid response: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("unusable data: {0}")]
    Data(&'static str),
}

/// Converts a JSON float, dropping binary noise such as 141.8300018310547.
fn decimal(value: f64) -> Option<Decimal> {
    Decimal::from_f64(value).map(|number| number.round_dp(4).normalize())
}
