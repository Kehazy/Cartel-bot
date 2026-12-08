use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::Json;
use futures::{SinkExt, StreamExt};
use nexus_core::{LogCategory, Sf};
use nexus_db::EventFilter;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

use crate::auth::{require_guild, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

#[derive(Deserialize)]
pub struct LogQuery {
    category: Option<String>,
    kind: Option<String>,
    user: Option<String>,
    search: Option<String>,
    before: Option<i64>,
    limit: Option<i64>,
}

pub async fn list(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Query(q): Query<LogQuery>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let category = match q.category.as_deref().filter(|c| !c.is_empty()) {
        Some(c) => Some(LogCategory::parse(c).ok_or_else(|| ApiError::bad_request("Catégorie inconnue"))?.as_str().to_string()),
        None => None,
    };
    let kind = q.kind.filter(|k| !k.is_empty() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let user_id = match q.user.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(s.parse::<u64>().map_err(|_| ApiError::bad_request("Identifiant invalide"))? as i64),
        None => None,
    };
    let search = q.search.filter(|s| !s.trim().is_empty()).map(|s| s.chars().take(100).collect());
    let rows = state
        .bot
        .db
        .list_events(g as i64, &EventFilter { category, kind, user_id, search, before_id: q.before, limit: q.limit.unwrap_or(50) })
        .await?;
    Ok(Json(json!(rows)))
}

/// Flux temps réel des évènements d'un serveur (authentifié par le cookie de session).
pub async fn ws(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, upgrade: WebSocketUpgrade) -> ApiResult<Response> {
    let g = require_guild(&state, &user, &gid).await?;
    Ok(upgrade.max_message_size(4096).on_upgrade(move |socket| stream(socket, state, g)))
}

async fn stream(socket: WebSocket, state: AppState, guild: u64) {
    let (mut tx, mut rx) = socket.split();
    let mut events = state.bot.bus.subscribe();
    let mut ping = tokio::time::interval(Duration::from_secs(25));
    let _ = tx.send(Message::Text(json!({ "type": "hello" }).to_string())).await;
    loop {
        tokio::select! {
            ev = events.recv() => match ev {
                Ok(ev) if ev.guild_id == Sf(guild) => {
                    let payload = json!({ "type": "event", "event": ev }).to_string();
                    if tx.send(Message::Text(payload)).await.is_err() { break; }
                }
                Ok(_) => {}
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
            msg = rx.next() => match msg {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
            _ = ping.tick() => {
                if tx.send(Message::Ping(Vec::new())).await.is_err() { break; }
            }
        }
    }
}
