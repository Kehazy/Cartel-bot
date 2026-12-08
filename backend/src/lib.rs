//! API REST + WebSocket du dashboard du Cartel (axum).

mod auth;
mod error;
pub mod ratelimit;
mod routes;

use anyhow::Result;
use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderValue, Method};
use axum::middleware;
use axum::Router;
use dashmap::DashMap;
use nexus_bot::BotState;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

pub use error::ApiError;

#[derive(Clone)]
pub struct AppState {
    pub bot: Arc<BotState>,
    pub limiter: Arc<ratelimit::RateLimiter>,
    /// Cache des profils utilisateurs résolus (id -> (instant, profil)).
    pub users: Arc<DashMap<u64, (Instant, routes::guilds::UserInfo)>>,
}

impl AppState {
    pub fn new(bot: Arc<BotState>) -> Self {
        Self {
            limiter: Arc::new(ratelimit::RateLimiter::new(bot.settings.rate_limit_per_minute)),
            users: Arc::new(DashMap::new()),
            bot,
        }
    }
}

pub fn router(state: AppState) -> Router {
    let settings = &state.bot.settings;
    let api = routes::router()
        .layer(middleware::from_fn_with_state(state.clone(), auth::csrf_guard))
        .layer(middleware::from_fn_with_state(state.clone(), ratelimit::middleware))
        .layer(DefaultBodyLimit::max(1024 * 1024));

    let static_dir = settings.static_dir.clone();
    let index = format!("{}/index.html", static_dir.trim_end_matches('/'));
    let spa = ServeDir::new(&static_dir).fallback(ServeFile::new(index));

    let origin = settings.frontend_url.trim_end_matches('/').parse::<HeaderValue>().ok();
    let mut cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE, header::HeaderName::from_static("x-nexus-csrf")])
        .allow_credentials(true);
    if let Some(o) = origin {
        cors = cors.allow_origin(o);
    }

    Router::new()
        .nest("/api", api)
        .fallback_service(spa)
        .layer(cors)
        .layer(SetResponseHeaderLayer::overriding(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")))
        .layer(SetResponseHeaderLayer::overriding(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")))
        .layer(SetResponseHeaderLayer::overriding(header::REFERRER_POLICY, HeaderValue::from_static("strict-origin-when-cross-origin")))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' data: blob: https:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src 'self' ws: wss:; script-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'; object-src 'none'",
            ),
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn serve(bot: Arc<BotState>) -> Result<()> {
    let addr: SocketAddr = bot.settings.bind_addr.parse()?;
    let app = router(AppState::new(bot));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("dashboard et API disponibles sur http://{addr}");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}
