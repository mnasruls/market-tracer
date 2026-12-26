//! The assets being tracked, shared by the API and every background job.

use std::sync::Arc;

use sqlx::PgPool;
use tokio::{
    sync::{Mutex, watch},
    time::Interval,
};

use crate::{domain::instrument::Instrument, storage::database};

pub type Changes = watch::Receiver<Arc<[Instrument]>>;

/// Jobs read `current` for every round and wake up on `subscribe`, so a change
/// takes effect without a restart.
pub struct Watchlist {
    list: watch::Sender<Arc<[Instrument]>>,
    /// Keeps an older reading from replacing a newer one.
    reloading: Mutex<()>,
}

impl Watchlist {
    pub async fn load(pool: &PgPool) -> Result<Self, sqlx::Error> {
        let list = database::active_instruments(pool).await?;
        Ok(Self { list: watch::Sender::new(list.into()), reloading: Mutex::default() })
    }

    /// Reads the list again and tells every job.
    pub async fn reload(&self, pool: &PgPool) -> Result<(), sqlx::Error> {
        let _guard = self.reloading.lock().await;
        self.list.send_replace(database::active_instruments(pool).await?.into());
        Ok(())
    }

    pub fn current(&self) -> Arc<[Instrument]> {
        self.list.borrow().clone()
    }

    pub fn contains(&self, symbol: &str) -> bool {
        self.list.borrow().iter().any(|item| item.symbol == symbol)
    }

    pub fn subscribe(&self) -> Changes {
        self.list.subscribe()
    }
}

/// Waits for the next round. True when it is a scheduled one, false when the
/// list changed.
pub async fn tick_or_change(ticks: &mut Interval, changes: &mut Changes) -> bool {
    tokio::select! {
        _ = ticks.tick() => true,
        Ok(()) = changes.changed() => false,
    }
}
