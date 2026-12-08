use axum::extract::{Path, Query, State};
use axum::Json;
use nexus_bot::moderation::{self as modm, ModKind, ModRequest};
use serde::Deserialize;
use serde_json::{json, Value};
use serenity::all::{ChannelId, GuildId};

use crate::auth::{require_guild, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

#[derive(Deserialize)]
pub struct SanctionQuery {
    user: Option<String>,
    kind: Option<String>,
    before: Option<i64>,
    limit: Option<i64>,
}

const KINDS: &[&str] = &["ban", "unban", "kick", "timeout", "untimeout", "warn", "quarantine"];

pub async fn sanctions(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Query(q): Query<SanctionQuery>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let uid = match q.user.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(s.parse::<u64>().map_err(|_| ApiError::bad_request("Identifiant utilisateur invalide"))? as i64),
        None => None,
    };
    let kind = q.kind.as_deref().filter(|k| !k.is_empty());
    if let Some(k) = kind {
        if !KINDS.contains(&k) {
            return Err(ApiError::bad_request("Type de sanction invalide"));
        }
    }
    let rows = state.bot.db.list_sanctions(g as i64, uid, kind, q.before, q.limit.unwrap_or(50)).await?;
    Ok(Json(json!(rows)))
}

#[derive(Deserialize)]
pub struct ActionBody {
    kind: ModKind,
    user_id: String,
    reason: Option<String>,
    duration_minutes: Option<u64>,
    delete_message_days: Option<u8>,
}

pub async fn action(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(b): Json<ActionBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let target: u64 = b.user_id.trim().parse().map_err(|_| ApiError::bad_request("Identifiant utilisateur invalide"))?;
    let reason = b.reason.unwrap_or_default();
    if reason.chars().count() > 500 {
        return Err(ApiError::bad_request("Raison trop longue (500 caractères max)"));
    }
    let duration = match b.kind {
        ModKind::Timeout => {
            let m = b.duration_minutes.ok_or_else(|| ApiError::bad_request("Durée requise"))?;
            if !(1..=40_320).contains(&m) {
                return Err(ApiError::bad_request("Durée entre 1 minute et 28 jours"));
            }
            Some(m * 60)
        }
        _ => None,
    };
    let row = modm::execute(
        &state.bot,
        ModRequest {
            guild: g,
            target,
            moderator: user.user_id,
            kind: b.kind,
            reason,
            duration_secs: duration,
            delete_message_days: b.delete_message_days.unwrap_or(0).min(7),
            source: "dashboard",
        },
    )
    .await?;
    Ok(Json(json!(row)))
}

pub async fn revoke(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    modm::revoke(&state.bot, g, id, user.user_id).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn bans(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let d = state.bot.d();
    let bans = d.http.get_bans(GuildId::new(g), None, Some(200)).await.map_err(|e| ApiError::bad_request(format!("Liste des bannis indisponible : {e}")))?;
    Ok(Json(json!(bans
        .iter()
        .map(|b| json!({ "user": { "id": b.user.id.to_string(), "username": b.user.name, "avatar": nexus_bot::util::avatar_png(&b.user) }, "reason": b.reason }))
        .collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct LockBody {
    locked: bool,
    reason: Option<String>,
}

fn channel_in_guild(state: &AppState, g: u64, cid: &str) -> ApiResult<ChannelId> {
    let c: u64 = cid.parse().map_err(|_| ApiError::bad_request("Salon invalide"))?;
    let ok = state.bot.d().cache.guild(GuildId::new(g)).map(|gg| gg.channels.contains_key(&ChannelId::new(c))).unwrap_or(false);
    if !ok {
        return Err(ApiError::not_found("Salon introuvable sur ce serveur"));
    }
    Ok(ChannelId::new(c))
}

pub async fn lock_channel(State(state): State<AppState>, user: AuthUser, Path((gid, cid)): Path<(String, String)>, Json(b): Json<LockBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let ch = channel_in_guild(&state, g, &cid)?;
    let reason = b.reason.unwrap_or_else(|| format!("Dashboard ({})", user.username));
    modm::set_channel_lock(&state.bot, GuildId::new(g), ch, b.locked, &nexus_bot::util::truncate(&reason, 300)).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct PurgeBody {
    amount: u8,
    user_id: Option<String>,
}

pub async fn purge_channel(State(state): State<AppState>, user: AuthUser, Path((gid, cid)): Path<(String, String)>, Json(b): Json<PurgeBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let ch = channel_in_guild(&state, g, &cid)?;
    if !(1..=100).contains(&b.amount) {
        return Err(ApiError::bad_request("Entre 1 et 100 messages"));
    }
    let only: Option<u64> = match b.user_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(s.parse().map_err(|_| ApiError::bad_request("Identifiant invalide"))?),
        None => None,
    };
    let n = modm::purge(&state.bot, ch, b.amount, move |m| only.map(|u| m.author.id.get() == u).unwrap_or(true)).await?;
    nexus_bot::modules::logs::log(
        &state.bot,
        nexus_bot::modules::logs::LogEntry::new(g, nexus_core::LogCategory::Moderation, "purge", format!("{n} message(s) supprimé(s) dans <#{ch}> depuis le dashboard")).actor(user.user_id),
    )
    .await;
    Ok(Json(json!({ "deleted": n })))
}
