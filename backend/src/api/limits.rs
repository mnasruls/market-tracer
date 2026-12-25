use std::{
    collections::HashMap,
    net::{IpAddr, Ipv6Addr, SocketAddr},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::error::ApiError;

/// The address limits are counted against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Client(pub IpAddr);

impl Client {
    /// One IPv6 user usually controls a whole /64, so count that as one client.
    fn new(ip: IpAddr) -> Self {
        Self(match ip.to_canonical() {
            IpAddr::V6(ip) => {
                let s = ip.segments();
                IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
            }
            ip => ip,
        })
    }
}

const WINDOW: Duration = Duration::from_secs(60);

/// Fixed-window request counter per client.
pub struct RateLimiter {
    limit: u32,
    windows: Mutex<Windows>,
}

struct Windows {
    counts: HashMap<Client, (Instant, u32)>,
    cleaned: Instant,
}

impl RateLimiter {
    pub fn new(limit: u32) -> Self {
        let windows = Windows { counts: HashMap::new(), cleaned: Instant::now() };
        Self { limit, windows: Mutex::new(windows) }
    }

    pub fn allow(&self, client: Client, now: Instant) -> bool {
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        if now.duration_since(windows.cleaned) >= WINDOW {
            windows.counts.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
            windows.cleaned = now;
        }
        let (start, count) = windows.counts.entry(client).or_insert((now, 0));
        if now.duration_since(*start) >= WINDOW {
            (*start, *count) = (now, 0);
        }
        *count = count.saturating_add(1);
        *count <= self.limit
    }
}

/// Caps concurrent event streams per client and overall.
pub struct StreamSlots {
    per_client: usize,
    total: usize,
    open: Mutex<HashMap<Client, usize>>,
}

/// Holds a stream slot until dropped.
pub struct Slot {
    slots: Arc<StreamSlots>,
    client: Client,
}

impl StreamSlots {
    pub fn new(per_client: usize, total: usize) -> Self {
        Self { per_client, total, open: Mutex::default() }
    }

    pub fn count(&self) -> usize {
        self.open.lock().unwrap_or_else(PoisonError::into_inner).values().sum()
    }

    pub fn acquire(self: &Arc<Self>, client: Client) -> Option<Slot> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let total: usize = open.values().sum();
        let mine = open.get(&client).copied().unwrap_or(0);
        if total >= self.total || mine >= self.per_client {
            return None;
        }
        open.insert(client, mine + 1);
        Some(Slot { slots: self.clone(), client })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut open = self.slots.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = open.get_mut(&self.client) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.client);
            }
        }
    }
}

/// Attaches the client address to the request.
pub async fn identify(
    State(trust_proxy): State<bool>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut request: Request,
    next: Next,
) -> Response {
    let forwarded = trust_proxy
        .then(|| request.headers().get("x-real-ip")?.to_str().ok()?.parse().ok())
        .flatten();
    request.extensions_mut().insert(Client::new(forwarded.unwrap_or(peer.ip())));
    next.run(request).await
}

pub async fn enforce(
    State(limiter): State<Arc<RateLimiter>>,
    request: Request,
    next: Next,
) -> Response {
    let allowed = request
        .extensions()
        .get::<Client>()
        .is_some_and(|client| limiter.allow(*client, Instant::now()));
    if allowed { next.run(request).await } else { ApiError::TooManyRequests.into_response() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(ip: &str) -> Client {
        Client::new(ip.parse().unwrap())
    }

    #[test]
    fn limits_each_client_separately_and_resets() {
        let limiter = RateLimiter::new(2);
        let start = Instant::now();
        assert!(limiter.allow(client("10.0.0.1"), start));
        assert!(limiter.allow(client("10.0.0.1"), start));
        assert!(!limiter.allow(client("10.0.0.1"), start));
        assert!(limiter.allow(client("10.0.0.2"), start));
        assert!(limiter.allow(client("10.0.0.1"), start + WINDOW));
    }

    #[test]
    fn forgets_idle_clients() {
        let limiter = RateLimiter::new(2);
        let start = Instant::now();
        limiter.allow(client("10.0.0.1"), start);
        limiter.allow(client("10.0.0.2"), start + WINDOW * 2);
        assert_eq!(limiter.windows.lock().unwrap().counts.len(), 1);
    }

    #[test]
    fn groups_ipv6_clients_by_network() {
        assert_eq!(client("2001:db8::1"), client("2001:db8::ffff"));
        assert_ne!(client("2001:db8::1"), client("2001:db8:0:1::1"));
        assert_eq!(client("::ffff:10.0.0.1"), client("10.0.0.1"));
    }

    #[test]
    fn stream_slots_are_released_on_drop() {
        let slots = Arc::new(StreamSlots::new(1, 2));
        let first = slots.acquire(client("10.0.0.1"));
        assert!(first.is_some());
        assert!(slots.acquire(client("10.0.0.1")).is_none(), "per-client cap");
        let _second = slots.acquire(client("10.0.0.2")).unwrap();
        assert!(slots.acquire(client("10.0.0.3")).is_none(), "total cap");
        drop(first);
        assert!(slots.acquire(client("10.0.0.1")).is_some());
    }
}
