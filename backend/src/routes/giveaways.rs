use axum::extract::{Path, State};
use axum::Json;
use nexus_bot::giveaways::{self as gw, GiveawayInput};
use serde::Deserialize;
use serde_json::{json, Value};
use serenity::all::{ChannelId, GuildId, MessageId};

use crate::auth::{require_guild, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

fn to_json(g: &nexus_db::GiveawayRow, entries: i64) -> Value {
    let mut v = json!(g);
    v["entries"] = json!(entries);
    v["seed"] = json!(g.public_seed());
    v["winner_ids"] = json!(g.winner_ids().iter().map(|w| w.to_string()).collect::<Vec<_>>());
    v
}

pub async fn list(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let rows = state.bot.db.list_giveaways(g as i64, 100).await?;
    let mut out = Vec::with_capacity(rows.len());
    for r in &rows {
        out.push(to_json(r, state.bot.db.count_entries(r.id).await?));
    }
    Ok(Json(json!(out)))
}

async fn owned(state: &AppState, g: u64, id: i64) -> ApiResult<nexus_db::GiveawayRow> {
    match state.bot.db.get_giveaway(id).await? {
        Some(r) if r.guild_id as u64 == g => Ok(r),
        _ => Err(ApiError::not_found("Giveaway introuvable")),
    }
}

pub async fn detail(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let r = owned(&state, g, id).await?;
    let entries = state.bot.db.giveaway_entries(id).await?;
    let mut v = to_json(&r, entries.len() as i64);
    v["participants"] = json!(entries.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    if let Some(seed) = r.public_seed() {
        let recomputed = gw::draw(seed, &entries, r.winners_count as usize, 0);
        v["verification"] = json!({
            "commitment_valid": gw::verify_commitment(seed, &r.commitment),
            "recomputed_winners": recomputed.iter().map(|w| w.to_string()).collect::<Vec<_>>(),
            "algorithm": "Participants triés par ID croissant. Tour i : h = SHA256(graine || \"nexus-draw\" || i sur 8 octets big-endian) ; index = u64(h[0..8]) mod nombre restant ; le gagnant est retiré.",
        });
    }
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct CreateBody {
    channel_id: String,
    prize: String,
    description: Option<String>,
    winners: u32,
    duration_minutes: u64,
    required_role_id: Option<String>,
    min_account_age_days: Option<u32>,
    min_level: Option<u32>,
}

pub async fn create(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(b): Json<CreateBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let channel: u64 = b.channel_id.parse().map_err(|_| ApiError::bad_request("Salon invalide"))?;
    let in_guild = state.bot.d().cache.guild(GuildId::new(g)).map(|gg| gg.channels.contains_key(&ChannelId::new(channel))).unwrap_or(false);
    if !in_guild {
        return Err(ApiError::bad_request("Ce salon n'appartient pas au serveur"));
    }
    let required_role = match b.required_role_id.as_deref().filter(|s| !s.is_empty()) {
        Some(r) => Some(r.parse::<u64>().map_err(|_| ApiError::bad_request("Rôle invalide"))?),
        None => None,
    };
    let row = gw::create(
        &state.bot,
        GiveawayInput {
            guild: g,
            channel,
            host: user.user_id,
            prize: b.prize,
            description: b.description.unwrap_or_default(),
            winners: b.winners,
            duration_secs: b.duration_minutes.saturating_mul(60),
            required_role,
            min_account_age_days: b.min_account_age_days.unwrap_or(0),
            min_level: b.min_level.unwrap_or(0),
        },
    )
    .await?;
    Ok(Json(to_json(&row, 0)))
}

pub async fn end(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    owned(&state, g, id).await?;
    let r = gw::end(&state.bot, id, Some(user.user_id)).await?;
    let n = state.bot.db.count_entries(id).await?;
    Ok(Json(to_json(&r, n)))
}

#[derive(Deserialize)]
pub struct RerollBody {
    count: Option<u32>,
}

pub async fn reroll(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>, Json(b): Json<RerollBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    owned(&state, g, id).await?;
    let winners = gw::reroll(&state.bot, id, b.count.unwrap_or(1), Some(user.user_id)).await?;
    Ok(Json(json!({ "winners": winners.iter().map(|w| w.to_string()).collect::<Vec<_>>() })))
}

/// Annule et supprime un giveaway (et son message Discord).
pub async fn remove(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let r = owned(&state, g, id).await?;
    if let Some(mid) = r.message_id {
        let _ = ChannelId::new(r.channel_id as u64).delete_message(state.bot.d(), MessageId::new(mid as u64)).await;
    }
    state.bot.db.delete_giveaway(g as i64, id).await?;
    nexus_bot::modules::logs::log(
        &state.bot,
        nexus_bot::modules::logs::LogEntry::new(g, nexus_core::LogCategory::Giveaways, "giveaway_delete", format!("Giveaway #{id} supprimé : {}", r.prize)).actor(user.user_id),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}
