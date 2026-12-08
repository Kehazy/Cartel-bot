//! Limitation de débit par adresse IP (fenêtre fixe d'une minute).
//! Les routes d'authentification ont une limite plus stricte.

use axum::extract::{ConnectInfo, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use dashmap::DashMap;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use crate::{ApiError, AppState};

pub struct RateLimiter {
    per_minute: u32,
    buckets: DashMap<(IpAddr, bool), (Instant, u32)>,
}

impl RateLimiter {
    pub fn new(per_minute: u32) -> Self {
        Self { per_minute: per_minute.max(10), buckets: DashMap::new() }
    }

    /// Retourne `Some(secondes)` si la limite est dépassée.
    pub fn check(&self, ip: IpAddr, strict: bool) -> Option<u64> {
        let limit = if strict { 15 } else { self.per_minute };
        // Le verrou de l'entrée DashMap doit être relâché avant tout appel à `len()`/`retain()`
        // (qui verrouillent toutes les partitions), sinon interblocage.
        let exceeded = {
            let mut e = self.buckets.entry((ip, strict)).or_insert((Instant::now(), 0));
            if e.0.elapsed() >= Duration::from_secs(60) {
                *e = (Instant::now(), 0);
            }
            e.1 += 1;
            (e.1 > limit).then(|| 60u64.saturating_sub(e.0.elapsed().as_secs()))
        };
        if exceeded.is_none() && self.buckets.len() > 50_000 {
            self.buckets.retain(|_, v| v.0.elapsed() < Duration::from_secs(60));
        }
        exceeded
    }
}

pub async fn middleware(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip())
        .unwrap_or(IpAddr::from([0, 0, 0, 0]));
    let strict = req.uri().path().starts_with("/auth/") || req.uri().path().starts_with("/api/auth/");
    if let Some(retry) = state.limiter.check(ip, strict) {
        let mut resp = ApiError::new(StatusCode::TOO_MANY_REQUESTS, format!("Trop de requêtes, réessayez dans {retry} s")).into_response();
        if let Ok(v) = retry.to_string().parse() {
            resp.headers_mut().insert("retry-after", v);
        }
        return resp;
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits() {
        let r = RateLimiter::new(10);
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        for _ in 0..10 {
            assert!(r.check(ip, false).is_none());
        }
        assert!(r.check(ip, false).is_some());
        assert!(r.check(ip, true).is_none(), "compteurs séparés");
    }
}
