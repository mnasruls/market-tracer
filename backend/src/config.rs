use std::{env, net::SocketAddr, str::FromStr};

use anyhow::{Context, Result};
use rust_decimal::Decimal;

/// Settings from the environment. Not `Debug`, so URLs with passwords cannot
/// be logged by accident.
pub struct Config {
    pub database_url: String,
    /// Owner credentials for migrations. Falls back to `database_url`.
    pub migration_database_url: Option<String>,
    pub redis_url: String,
    pub bind_addr: SocketAddr,
    pub cors_origin: Option<String>,
    /// Read the client address from `X-Real-IP`. Only safe behind our proxy.
    pub trust_proxy: bool,
    pub log_json: bool,
    /// Alerts. Off by default because the app has no login.
    pub personal_features: bool,
    /// Addresses the page is opened at. Personal endpoints refuse all others.
    pub web_origins: Vec<String>,
    pub telegram_bot_token: Option<String>,
    pub telegram_chat_id: Option<String>,
    /// Switches on the daily summary, which costs money.
    pub anthropic_api_key: Option<String>,
    /// The most the summary may cost in a calendar month, in US dollars.
    pub summary_monthly_limit: Decimal,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            migration_database_url: optional("MIGRATION_DATABASE_URL"),
            redis_url: required("REDIS_URL")?,
            bind_addr: parsed("BIND_ADDR", "127.0.0.1:8090")?,
            cors_origin: optional("CORS_ORIGIN"),
            trust_proxy: parsed("TRUST_PROXY", "false")?,
            log_json: parsed("LOG_JSON", "false")?,
            personal_features: parsed("PERSONAL_FEATURES", "false")?,
            web_origins: list("WEB_ORIGINS"),
            telegram_bot_token: optional("TELEGRAM_BOT_TOKEN"),
            telegram_chat_id: optional("TELEGRAM_CHAT_ID"),
            anthropic_api_key: optional("ANTHROPIC_API_KEY"),
            summary_monthly_limit: parsed("SUMMARY_MONTHLY_LIMIT_USD", "5")?,
        })
    }
}

fn optional(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// Comma-separated values, without spaces or trailing slashes.
fn list(name: &str) -> Vec<String> {
    optional(name)
        .unwrap_or_default()
        .split(',')
        .map(|value| value.trim().trim_end_matches('/').to_owned())
        .filter(|value| !value.is_empty())
        .collect()
}

fn required(name: &str) -> Result<String> {
    optional(name).with_context(|| format!("{name} is not set"))
}

fn parsed<T>(name: &str, default: &str) -> Result<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    let value = optional(name).unwrap_or_else(|| default.into());
    value.parse().with_context(|| format!("{name} is invalid"))
}
