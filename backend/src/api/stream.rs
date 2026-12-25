use std::{convert::Infallible, time::Duration};

use axum::{
    Extension,
    extract::State,
    http::{HeaderName, header},
    response::{
        IntoResponse,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::{Stream, StreamExt, stream};
use tokio_stream::wrappers::{BroadcastStream, errors::BroadcastStreamRecvError};

use super::{
    AppState,
    error::ApiError,
    limits::{Client, Slot},
};

/// Sends every current quote once, then each update as it happens.
pub async fn quotes(
    State(state): State<AppState>,
    Extension(client): Extension<Client>,
) -> Result<impl IntoResponse, ApiError> {
    let slot = state.slots.acquire(client).ok_or(ApiError::TooManyRequests)?;
    let headers: [(HeaderName, &str); 2] =
        [(header::CACHE_CONTROL, "no-store"), (HeaderName::from_static("x-accel-buffering"), "no")];
    let keep_alive = KeepAlive::new().interval(Duration::from_secs(15));
    Ok((headers, Sse::new(events(state, slot)).keep_alive(keep_alive)))
}

fn events(state: AppState, slot: Slot) -> impl Stream<Item = Result<Event, Infallible>> {
    // Subscribing before the snapshot means no update can fall in between.
    let updates = BroadcastStream::new(state.hub.subscribe());
    let first = snapshot(&state);
    let shutdown = state.shutdown.clone();
    let updates = updates.map(move |update| {
        // The slot lives as long as this stream.
        let _held = &slot;
        match update {
            Ok(view) => named("quote", &view),
            // This browser fell behind, so resend the full state.
            Err(BroadcastStreamRecvError::Lagged(_)) => snapshot(&state),
        }
    });
    stream::iter([first])
        .chain(updates)
        .map(Ok)
        .take_until(async move { shutdown.cancelled().await })
}

fn snapshot(state: &AppState) -> Event {
    named("snapshot", &state.hub.snapshot())
}

fn named<T: serde::Serialize>(name: &str, data: &T) -> Event {
    Event::default()
        .event(name)
        .json_data(data)
        .unwrap_or_else(|_| Event::default().comment("serialization failed"))
}
