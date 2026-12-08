//! Permissions des salons (textuels, vocaux, conférences, catégories…), processus de vérification
//! et configuration de sécurité recommandée.

use axum::extract::{Path, State};
use axum::Json;
use nexus_bot::modules::{honeypot, setup, verification};
use serde::Deserialize;
use serde_json::{json, Value};
use serenity::all::{ChannelId, ChannelType, GuildId, PermissionOverwrite, PermissionOverwriteType, Permissions, RoleId, UserId};

use crate::auth::{require_guild, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// Permissions modifiables depuis le panel (salons textuels, vocaux et conférences).
fn editable() -> Permissions {
    Permissions::CREATE_INSTANT_INVITE
        | Permissions::MANAGE_CHANNELS
        | Permissions::MANAGE_ROLES
        | Permissions::MANAGE_WEBHOOKS
        | Permissions::VIEW_CHANNEL
        | Permissions::SEND_MESSAGES
        | Permissions::SEND_MESSAGES_IN_THREADS
        | Permissions::CREATE_PUBLIC_THREADS
        | Permissions::CREATE_PRIVATE_THREADS
        | Permissions::MANAGE_THREADS
        | Permissions::EMBED_LINKS
        | Permissions::ATTACH_FILES
        | Permissions::ADD_REACTIONS
        | Permissions::USE_EXTERNAL_EMOJIS
        | Permissions::USE_EXTERNAL_STICKERS
        | Permissions::MENTION_EVERYONE
        | Permissions::MANAGE_MESSAGES
        | Permissions::READ_MESSAGE_HISTORY
        | Permissions::SEND_TTS_MESSAGES
        | Permissions::USE_APPLICATION_COMMANDS
        | Permissions::SEND_VOICE_MESSAGES
        | Permissions::SEND_POLLS
        | Permissions::CONNECT
        | Permissions::SPEAK
        | Permissions::STREAM
        | Permissions::USE_VAD
        | Permissions::PRIORITY_SPEAKER
        | Permissions::MUTE_MEMBERS
        | Permissions::DEAFEN_MEMBERS
        | Permissions::MOVE_MEMBERS
        | Permissions::USE_EMBEDDED_ACTIVITIES
        | Permissions::USE_SOUNDBOARD
        | Permissions::USE_EXTERNAL_SOUNDS
        | Permissions::REQUEST_TO_SPEAK
        | Permissions::MANAGE_EVENTS
}

fn kind_str(k: ChannelType) -> &'static str {
    match k {
        ChannelType::Text => "text",
        ChannelType::Voice => "voice",
        ChannelType::Category => "category",
        ChannelType::News => "news",
        ChannelType::Stage => "stage",
        ChannelType::Forum => "forum",
        _ => "other",
    }
}

fn overwrites_json(list: &[PermissionOverwrite]) -> Vec<Value> {
    list.iter()
        .map(|o| {
            let (kind, id) = match o.kind {
                PermissionOverwriteType::Role(r) => ("role", r.get()),
                PermissionOverwriteType::Member(u) => ("member", u.get()),
                _ => ("other", 0),
            };
            json!({ "type": kind, "id": id.to_string(), "allow": o.allow.bits().to_string(), "deny": o.deny.bits().to_string() })
        })
        .collect()
}

fn channel_of(state: &AppState, g: u64, cid: &str) -> ApiResult<ChannelId> {
    let c: u64 = cid.parse().map_err(|_| ApiError::bad_request("Salon invalide"))?;
    let ok = state.bot.d().cache.guild(GuildId::new(g)).map(|gg| gg.channels.contains_key(&ChannelId::new(c))).unwrap_or(false);
    if !ok {
        return Err(ApiError::not_found("Salon introuvable sur ce serveur"));
    }
    Ok(ChannelId::new(c))
}

/// Relit le salon via l'API Discord (le cache peut avoir quelques millisecondes de retard).
async fn fresh(state: &AppState, ch: ChannelId) -> ApiResult<Json<Value>> {
    let c = state.bot.d().http.get_channel(ch).await.map_err(|e| ApiError::bad_request(format!("Lecture du salon impossible : {e}")))?;
    let c = c.guild().ok_or_else(|| ApiError::bad_request("Ce n'est pas un salon de serveur"))?;
    Ok(Json(json!({
        "id": c.id.to_string(),
        "name": c.name,
        "kind": kind_str(c.kind),
        "parent_id": c.parent_id.map(|p| p.to_string()),
        "overwrites": overwrites_json(&c.permission_overwrites),
        "editable": editable().bits().to_string(),
    })))
}

pub async fn permissions(State(state): State<AppState>, user: AuthUser, Path((gid, cid)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let ch = channel_of(&state, g, &cid)?;
    fresh(&state, ch).await
}

#[derive(Deserialize)]
pub struct OverwriteBody {
    allow: String,
    deny: String,
}

fn target(kind: &str, id: &str) -> ApiResult<PermissionOverwriteType> {
    let id: u64 = id.parse().ok().filter(|v| *v > 0).ok_or_else(|| ApiError::bad_request("Cible invalide"))?;
    match kind {
        "role" => Ok(PermissionOverwriteType::Role(RoleId::new(id))),
        "member" => Ok(PermissionOverwriteType::Member(UserId::new(id))),
        _ => Err(ApiError::bad_request("Type de cible invalide (role ou member)")),
    }
}

pub async fn set_overwrite(
    State(state): State<AppState>,
    user: AuthUser,
    Path((gid, cid, kind, id)): Path<(String, String, String, String)>,
    Json(b): Json<OverwriteBody>,
) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let ch = channel_of(&state, g, &cid)?;
    let t = target(&kind, &id)?;
    if let PermissionOverwriteType::Role(r) = t {
        let known = state.bot.d().cache.guild(GuildId::new(g)).map(|gg| gg.roles.contains_key(&r)).unwrap_or(false);
        if !known {
            return Err(ApiError::bad_request("Ce rôle n'existe pas sur le serveur"));
        }
    }
    let parse = |s: &str| s.parse::<u64>().map(Permissions::from_bits_truncate).map_err(|_| ApiError::bad_request("Permissions invalides"));
    let allow = parse(&b.allow)? & editable();
    let deny = parse(&b.deny)? & editable() & !allow;
    ch.create_permission(&state.bot.d().http, PermissionOverwrite { allow, deny, kind: t })
        .await
        .map_err(|e| ApiError::bad_request(format!("Discord a refusé la modification (le bot doit posséder les permissions qu'il accorde et « Gérer les permissions ») : {e}")))?;
    nexus_bot::modules::logs::log(
        &state.bot,
        nexus_bot::modules::logs::LogEntry::new(g, nexus_core::LogCategory::Server, "channel_permissions", format!("Permissions de <#{}> modifiées depuis le panel", ch.get()))
            .actor(user.user_id)
            .details(json!({ "cible": format!("{kind} {id}"), "autorisé": allow.bits().to_string(), "refusé": deny.bits().to_string() })),
    )
    .await;
    fresh(&state, ch).await
}

pub async fn delete_overwrite(State(state): State<AppState>, user: AuthUser, Path((gid, cid, kind, id)): Path<(String, String, String, String)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let ch = channel_of(&state, g, &cid)?;
    let t = target(&kind, &id)?;
    ch.delete_permission(&state.bot.d().http, t).await.map_err(|e| ApiError::bad_request(format!("Suppression impossible : {e}")))?;
    nexus_bot::modules::logs::log(
        &state.bot,
        nexus_bot::modules::logs::LogEntry::new(g, nexus_core::LogCategory::Server, "channel_permissions", format!("Permission spécifique retirée de <#{}> depuis le panel", ch.get())).actor(user.user_id),
    )
    .await;
    fresh(&state, ch).await
}

// ------------------------------------------------------------------ vérification

#[derive(Deserialize)]
pub struct VerificationSetupBody {
    #[serde(default)]
    restrict: bool,
}

pub async fn verification_setup(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(b): Json<VerificationSetupBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let steps = verification::setup(&state.bot, g, user.user_id, b.restrict).await.map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "steps": steps, "config": *state.bot.config(g).await })))
}

pub async fn verification_panel(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    verification::send_panel(&state.bot, g).await.map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn verification_unrestrict(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    verification::lift_restriction(&state.bot, g, user.user_id).await.map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "config": *state.bot.config(g).await })))
}

// ------------------------------------------------------------------ sécurité recommandée

pub async fn recommended_security(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let steps = setup::apply_recommended(&state.bot, g, user.user_id).await.map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "steps": steps, "config": *state.bot.config(g).await })))
}

pub async fn honeypot_warning(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let sent = honeypot::post_warning(&state.bot, g).await.map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "sent": sent })))
}
