use std::{env, net::SocketAddr, str::FromStr};

use anyhow::{Context, Result};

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
        })
    }
}

fn optional(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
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
