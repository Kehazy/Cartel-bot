use axum::extract::{Path, State};
use axum::Json;
use nexus_bot::modules::{lockdown as lockdown_mod, security as sec};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{require_guild, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

pub async fn status(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let db = &state.bot.db;
    let day_ago = nexus_core::now() - 86_400;
    Ok(Json(json!({
        "lockdown": db.get_lockdown(g as i64).await?,
        "raid_active": state.bot.trackers.raid_active(g),
        "quarantined": db.list_quarantines(g as i64).await?.len(),
        "security_events_24h": db.count_events_since(g as i64, "security", day_ago).await? + db.count_events_since(g as i64, "antiraid", day_ago).await?,
        "phishing_domains": state.bot.phishing.len(),
    })))
}

#[derive(Deserialize)]
pub struct LockdownBody {
    active: bool,
    minutes: Option<u32>,
    reason: Option<String>,
}

pub async fn lockdown(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(b): Json<LockdownBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    if b.active {
        let reason = b.reason.unwrap_or_else(|| "Lockdown depuis le dashboard".into());
        if reason.chars().count() > 300 {
            return Err(ApiError::bad_request("Raison trop longue"));
        }
        let minutes = b.minutes.filter(|m| *m > 0 && *m <= 10_080);
        lockdown_mod::activate(&state.bot, g, &reason, minutes, Some(user.user_id)).await?;
    } else {
        lockdown_mod::deactivate(&state.bot, g, Some(user.user_id)).await?;
    }
    Ok(Json(json!({ "lockdown": state.bot.db.get_lockdown(g as i64).await? })))
}

pub async fn quarantines(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    Ok(Json(json!(state.bot.db.list_quarantines(g as i64).await?)))
}

pub async fn release(State(state): State<AppState>, user: AuthUser, Path((gid, uid)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let u: u64 = uid.parse().map_err(|_| ApiError::bad_request("Identifiant invalide"))?;
    sec::release(&state.bot, g, u, Some(user.user_id)).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn honeypot_hits(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    Ok(Json(json!(state.bot.db.list_honeypot_hits(g as i64, 100).await?)))
}
