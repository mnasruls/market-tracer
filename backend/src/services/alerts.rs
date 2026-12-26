use std::{future::Future, sync::Arc, time::Duration};

use chrono::{TimeDelta, Utc};
use sqlx::PgPool;
use tokio::{
    sync::broadcast::error::RecvError,
    time::{MissedTickBehavior, interval},
};
use tracing::{info, warn};

use super::{
    hub::{Hub, QuoteView},
    watchlist::Watchlist,
};
use crate::{
    domain::{
        alert::{Action, evaluate, message},
        instrument::Instrument,
    },
    providers::{ProviderError, telegram::Telegram},
    storage::alerts as store,
};

const DELIVERY_POLL: Duration = Duration::from_secs(2);
/// An alert older than this is no longer useful.
const GIVE_UP_AFTER: TimeDelta = TimeDelta::hours(6);

/// Checks every price update against the stored alerts.
pub async fn watch(pool: PgPool, hub: Arc<Hub>, watchlist: Arc<Watchlist>, deliver: bool) {
    let mut updates = hub.subscribe();
    let mut views = hub.snapshot();
    loop {
        for view in views.drain(..) {
            if let Err(error) = check(&pool, &view, &watchlist.current(), deliver).await {
                warn!(%error, symbol = view.quote.symbol, "checking alerts failed");
            }
        }
        match updates.recv().await {
            Ok(view) => views.push(view),
            // Updates were skipped, so look at every current price instead.
            Err(RecvError::Lagged(_)) => views = hub.snapshot(),
            Err(RecvError::Closed) => return,
        }
    }
}

pub async fn check(
    pool: &PgPool,
    view: &QuoteView,
    instruments: &[Instrument],
    deliver: bool,
) -> Result<(), sqlx::Error> {
    let quote = &view.quote;
    let Some(item) = instruments.iter().find(|item| item.symbol == quote.symbol) else {
        return Ok(());
    };
    for alert in store::active_for(pool, &quote.symbol).await? {
        match evaluate(&alert, quote, view.status) {
            Action::Nothing => {}
            Action::Rearm => store::rearm(pool, alert.id).await?,
            Action::Fire => {
                let text = message(&alert, quote, item);
                if store::fire(pool, &alert, quote.as_of, &text, deliver).await? {
                    info!(id = alert.id, symbol = alert.symbol, "alert fired");
                }
            }
        }
    }
    Ok(())
}

/// Delivers waiting messages. A crash right after sending can repeat a
/// message, which is better than losing it.
pub async fn deliver(pool: PgPool, telegram: Telegram) {
    let mut ticks = interval(DELIVERY_POLL);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        let telegram = &telegram;
        let sent = deliver_due(&pool, async |text: String| telegram.send(&text).await).await;
        if let Err(error) = sent {
            warn!(%error, "delivering alerts failed");
        }
    }
}

pub async fn deliver_due<F, Fut>(pool: &PgPool, send: F) -> Result<(), sqlx::Error>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<(), ProviderError>>,
{
    for event in store::due(pool).await? {
        match send(event.message).await {
            Ok(()) => store::finish(pool, event.id, true).await?,
            Err(error) => {
                warn!(%error, id = event.id, attempts = event.attempts + 1, "alert not delivered");
                if is_permanent(&error) || Utc::now() - event.created_at > GIVE_UP_AFTER {
                    store::finish(pool, event.id, false).await?;
                } else {
                    let seconds = 5 * 2i64.pow(event.attempts.clamp(0, 7) as u32);
                    store::retry_after(pool, event.id, TimeDelta::seconds(seconds)).await?;
                }
            }
        }
    }
    Ok(())
}

/// A wrong token or chat will not fix itself. Rate limits and outages will.
fn is_permanent(error: &ProviderError) -> bool {
    matches!(error, ProviderError::Status(400 | 401 | 403 | 404))
}
