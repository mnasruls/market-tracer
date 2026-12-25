use std::{net::SocketAddr, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use market_tracer::{
    api::{self, AppState, personal::Personal},
    config::Config,
    domain::market::Market,
    providers::{claude::Claude, http, telegram::Telegram},
    services::{alerts, events, history, hub::Hub, ingest, news, summary, task::supervise},
    storage::{cache::Cache, database},
};
use tokio::{net::TcpListener, signal, time::timeout};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    init_logging(config.log_json);
    // Dependencies may enable several TLS backends, so pick one explicitly.
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("a TLS provider is already installed"))?;

    if let Some(url) = &config.migration_database_url {
        let owner = database::connect(url).await.context("connecting for migrations")?;
        database::migrate(&owner).await.context("running migrations")?;
        owner.close().await;
    }
    let pool = database::connect(&config.database_url).await.context("connecting to Postgres")?;
    if config.migration_database_url.is_none() {
        database::migrate(&pool).await.context("running migrations")?;
    }

    let cache = Cache::new(&config.redis_url).context("configuring Redis")?;
    let instruments = database::active_instruments(&pool).await?;
    let client = http::client()?;
    let hub = Arc::new(Hub::new());
    ingest::restore_quotes(&hub, &cache, &instruments).await;

    let shutdown = CancellationToken::new();
    let tracker = TaskTracker::new();
    let run = |name| (&tracker, &shutdown, name);

    let crypto = ingest::quoted_by(&instruments, "binance");
    let stocks = ingest::quoted_by(&instruments, "yahoo");
    let gold = ingest::quoted_by(&instruments, "gold_api");

    let (tasks, token, name) = run("binance");
    let (h, items) = (hub.clone(), crypto.clone());
    supervise(tasks, token, name, move || ingest::stream_crypto(h.clone(), items.clone()));

    let (tasks, token, name) = run("hyperliquid");
    let (h, c) = (hub.clone(), client.clone());
    supervise(tasks, token, name, move || {
        ingest::fall_back_crypto(h.clone(), c.clone(), crypto.clone())
    });

    for (name, market) in [("idx", Market::Idx), ("nasdaq", Market::Nasdaq)] {
        let (tasks, token, name) = run(name);
        let (h, c, items) = (hub.clone(), client.clone(), stocks.clone());
        supervise(tasks, token, name, move || {
            ingest::poll_stocks(h.clone(), c.clone(), market, items.clone())
        });
    }

    let (tasks, token, name) = run("gold");
    let (h, c) = (hub.clone(), client.clone());
    supervise(tasks, token, name, move || ingest::poll_gold(h.clone(), c.clone(), gold.clone()));

    let (tasks, token, name) = run("cache-writer");
    let (h, c) = (hub.clone(), cache.clone());
    supervise(tasks, token, name, move || ingest::save_quotes(h.clone(), c.clone()));

    let (tasks, token, name) = run("status-watcher");
    let h = hub.clone();
    supervise(tasks, token, name, move || ingest::watch_statuses(h.clone()));

    let (tasks, token, name) = run("history");
    let (p, c, items) = (pool.clone(), client.clone(), instruments.clone());
    supervise(tasks, token, name, move || history::run(p.clone(), c.clone(), items.clone()));

    let (tasks, token, name) = run("news");
    let (p, c, items) = (pool.clone(), client.clone(), instruments.clone());
    supervise(tasks, token, name, move || news::run(p.clone(), c.clone(), items.clone()));

    let (tasks, token, name) = run("events");
    let (p, c, items) = (pool.clone(), client.clone(), instruments.clone());
    supervise(tasks, token, name, move || events::run(p.clone(), c.clone(), items.clone()));

    if let Some(key) = &config.anthropic_api_key {
        let claude = Claude::new(key).context("ANTHROPIC_API_KEY is not usable")?;
        let limit = config.summary_monthly_limit;
        let (tasks, token, name) = run("summary");
        let (p, items) = (pool.clone(), instruments.clone());
        supervise(tasks, token, name, move || {
            summary::run(p.clone(), items.clone(), claude.clone(), limit)
        });
    }

    let personal = personal_settings(&config, &client)?;
    if let Some(personal) = &personal {
        let (tasks, token, name) = run("alerts");
        let (p, h, items) = (pool.clone(), hub.clone(), instruments.clone());
        let deliver = personal.telegram.is_some();
        supervise(tasks, token, name, move || {
            alerts::watch(p.clone(), h.clone(), items.clone(), deliver)
        });
        let (tasks, token, name) = run("event-reminders");
        let (p, items) = (pool.clone(), instruments.clone());
        supervise(tasks, token, name, move || events::remind(p.clone(), items.clone(), deliver));
        if let Some(telegram) = personal.telegram.clone() {
            let (tasks, token, name) = run("alert-delivery");
            let p = pool.clone();
            supervise(tasks, token, name, move || alerts::deliver(p.clone(), telegram.clone()));
        }
    }
    tracker.close();

    let state = AppState::new(hub, pool.clone(), cache, instruments, shutdown.clone(), personal);
    let app = api::router(state, config.cors_origin.as_deref(), config.trust_proxy)?;
    let listener = TcpListener::bind(config.bind_addr).await.context("binding the port")?;
    info!(address = %config.bind_addr, "listening");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async move {
            wait_for_signal().await;
            info!("shutting down");
            shutdown.cancel();
        })
        .await?;
    let _ = timeout(Duration::from_secs(5), tracker.wait()).await;
    pool.close().await;
    Ok(())
}

fn personal_settings(config: &Config, client: &reqwest::Client) -> Result<Option<Personal>> {
    if !config.personal_features {
        return Ok(None);
    }
    anyhow::ensure!(!config.web_origins.is_empty(), "PERSONAL_FEATURES needs WEB_ORIGINS");
    let telegram = match (&config.telegram_bot_token, &config.telegram_chat_id) {
        (Some(token), Some(chat)) => Some(
            Telegram::new(client.clone(), token.clone(), chat.clone())
                .context("TELEGRAM_BOT_TOKEN is not a valid token")?,
        ),
        (None, None) => None,
        _ => anyhow::bail!("set both TELEGRAM_BOT_TOKEN and TELEGRAM_CHAT_ID, or neither"),
    };
    info!(telegram = telegram.is_some(), "personal features are on");
    Ok(Some(Personal { web_origins: config.web_origins.clone(), telegram, client: client.clone() }))
}

fn init_logging(json: bool) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    if json { builder.json().init() } else { builder.init() }
}

async fn wait_for_signal() {
    let interrupt = async {
        if signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}
