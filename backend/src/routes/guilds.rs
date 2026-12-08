use axum::extract::{Path, Query, State};
use axum::Json;
use nexus_core::{now, GuildConfig, LogCategory, SECTIONS};
use nexus_bot::modules::logs::{log, LogEntry};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use serenity::all::{ChannelType, GuildId, UserId};
use std::time::{Duration, Instant};

use crate::auth::{manageable_guilds, require_guild, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct UserInfo {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub avatar: String,
    pub bot: bool,
}

fn user_info(u: &serenity::all::User) -> UserInfo {
    UserInfo {
        id: u.id.to_string(),
        username: u.name.clone(),
        display_name: u.global_name.clone().unwrap_or_else(|| u.name.clone()),
        avatar: nexus_bot::util::avatar_png(u),
        bot: u.bot,
    }
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    let guilds = manageable_guilds(&state, &user).await?;
    let d = state.bot.d();
    let out: Vec<Value> = guilds
        .iter()
        .map(|g| {
            let gid: u64 = g.id.parse().unwrap_or(0);
            let present = gid != 0 && d.cache.guild(GuildId::new(gid)).is_some();
            json!({
                "id": g.id,
                "name": g.name,
                "icon": g.icon.as_ref().map(|i| format!("https://cdn.discordapp.com/icons/{}/{i}.png?size=128", g.id)),
                "owner": g.owner,
                "bot_present": present,
                "invite_url": state.bot.settings.invite_url(Some(gid)),
            })
        })
        .collect();
    Ok(Json(json!(out)))
}

pub async fn overview(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let d = state.bot.d();
    let guild = {
        let Some(gg) = d.cache.guild(GuildId::new(g)) else { return Err(ApiError::not_found("Serveur indisponible")) };
        json!({
            "id": gid,
            "name": gg.name,
            "icon": gg.icon_url(),
            "member_count": gg.member_count,
            "boost_count": gg.premium_subscription_count.unwrap_or(0),
            "boost_tier": u8::from(gg.premium_tier),
            "channels": gg.channels.len(),
            "roles": gg.roles.len(),
            "owner_id": gg.owner_id.to_string(),
            "created_at": GuildId::new(g).created_at().unix_timestamp(),
            "verification_level": u8::from(gg.verification_level),
        })
    };
    let db = &state.bot.db;
    let since = (chrono::Utc::now() - chrono::Duration::days(29)).format("%Y-%m-%d").to_string();
    let stats = db.stats_since(g as i64, &since).await?;
    let week_ago = (chrono::Utc::now() - chrono::Duration::days(6)).format("%Y-%m-%d").to_string();
    let mut totals = json!({ "joins": 0, "leaves": 0, "messages": 0, "boosts": 0, "mod_actions": 0, "security_events": 0 });
    for s in stats.iter().filter(|s| s.day >= week_ago) {
        for (k, v) in [("joins", s.joins), ("leaves", s.leaves), ("messages", s.messages), ("boosts", s.boosts), ("mod_actions", s.mod_actions), ("security_events", s.security_events)] {
            totals[k] = json!(totals[k].as_i64().unwrap_or(0) + v);
        }
    }
    // Inclut les messages encore en mémoire (non vidés en base).
    let pending = state.bot.message_counter.get(&g).map(|v| *v).unwrap_or(0);
    totals["messages"] = json!(totals["messages"].as_i64().unwrap_or(0) + pending);
    let cfg = state.bot.config(g).await;
    let recent = db.list_events(g as i64, &nexus_db::EventFilter { limit: 12, ..Default::default() }).await?;
    Ok(Json(json!({
        "guild": guild,
        "stats": stats,
        "totals_7d": totals,
        "open_tickets": db.count_open_tickets(g as i64).await?,
        "running_giveaways": db.count_running_giveaways(g as i64).await?,
        "lockdown": db.get_lockdown(g as i64).await?,
        "raid_active": state.bot.trackers.raid_active(g),
        "recent_events": recent,
        "modules": {
            "security": cfg.security.enabled,
            "honeypot": cfg.honeypot.enabled,
            "welcome": cfg.welcome.enabled,
            "goodbye": cfg.goodbye.enabled,
            "boost": cfg.boost.enabled,
            "automod": cfg.automod.enabled,
            "tickets": cfg.tickets.enabled,
            "suggestions": cfg.suggestions.enabled,
            "levels": cfg.levels.enabled,
            "counter": cfg.counter.enabled,
        },
        "bot": {
            "uptime_secs": now() - state.bot.started_at,
            "guilds": d.cache.guild_count(),
            "phishing_domains": state.bot.phishing.len(),
        }
    })))
}

fn channel_kind(k: ChannelType) -> &'static str {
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

pub async fn meta(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let d = state.bot.d();
    let bot_id = nexus_bot::util::bot_id(d);
    let Some(gg) = d.cache.guild(GuildId::new(g)) else { return Err(ApiError::not_found("Serveur indisponible")) };
    let mut channels: Vec<Value> = gg
        .channels
        .values()
        .map(|c| json!({ "id": c.id.to_string(), "name": c.name, "kind": channel_kind(c.kind), "parent_id": c.parent_id.map(|p| p.to_string()), "position": c.position }))
        .collect();
    channels.sort_by_key(|c| c["position"].as_u64().unwrap_or(0));
    let mut roles: Vec<Value> = gg
        .roles
        .values()
        .filter(|r| r.id.get() != g)
        .map(|r| json!({ "id": r.id.to_string(), "name": r.name, "color": format!("#{:06x}", r.colour.0), "position": r.position, "managed": r.managed }))
        .collect();
    roles.sort_by_key(|r| std::cmp::Reverse(r["position"].as_u64().unwrap_or(0)));
    let bot_top = gg.members.get(&bot_id).map(|m| nexus_bot::util::top_role_position(&gg, &m.roles)).unwrap_or(0);
    Ok(Json(json!({ "channels": channels, "roles": roles, "bot_top_role_position": bot_top, "bot_id": bot_id.to_string() })))
}

#[derive(Deserialize)]
pub struct StatsQuery {
    days: Option<i64>,
}

pub async fn stats(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Query(q): Query<StatsQuery>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let days = q.days.unwrap_or(30).clamp(1, 365);
    let since = (chrono::Utc::now() - chrono::Duration::days(days - 1)).format("%Y-%m-%d").to_string();
    Ok(Json(json!(state.bot.db.stats_since(g as i64, &since).await?)))
}

#[derive(Deserialize)]
pub struct UsersBody {
    ids: Vec<String>,
}

/// Résout des identifiants en profils (nom, avatar) pour l'affichage.
pub async fn resolve_users(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(body): Json<UsersBody>) -> ApiResult<Json<Value>> {
    require_guild(&state, &user, &gid).await?;
    let d = state.bot.d();
    let mut out = serde_json::Map::new();
    for id in body.ids.iter().take(100) {
        let Ok(uid) = id.parse::<u64>() else { continue };
        if uid == 0 {
            continue;
        }
        if let Some(e) = state.users.get(&uid) {
            if e.0.elapsed() < Duration::from_secs(1800) {
                out.insert(id.clone(), json!(e.1));
                continue;
            }
        }
        let cached = d.cache.user(UserId::new(uid)).map(|u| u.clone());
        let resolved = match cached {
            Some(u) => Some(u),
            None => d.http.get_user(UserId::new(uid)).await.ok(),
        };
        if let Some(u) = resolved {
            let info = user_info(&u);
            state.users.insert(uid, (Instant::now(), info.clone()));
            out.insert(id.clone(), json!(info));
        }
    }
    Ok(Json(Value::Object(out)))
}

#[derive(Deserialize)]
pub struct SearchQuery {
    q: String,
}

pub async fn search_members(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Query(q): Query<SearchQuery>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let query = q.q.trim();
    if query.is_empty() || query.len() > 32 {
        return Ok(Json(json!([])));
    }
    let d = state.bot.d();
    if let Ok(id) = query.parse::<u64>() {
        if let Ok(m) = GuildId::new(g).member(d, UserId::new(id)).await {
            return Ok(Json(json!([user_info(&m.user)])));
        }
    }
    let members = GuildId::new(g).search_members(&d.http, query, Some(10)).await.map_err(ApiError::internal)?;
    Ok(Json(json!(members.iter().map(|m| user_info(&m.user)).collect::<Vec<_>>())))
}

pub async fn get_config(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<GuildConfig>> {
    let g = require_guild(&state, &user, &gid).await?;
    Ok(Json((*state.bot.config(g).await).clone()))
}

async fn save(state: &AppState, g: u64, user: &AuthUser, cfg: GuildConfig, what: &str) -> ApiResult<Json<GuildConfig>> {
    cfg.validate().map_err(ApiError::validation)?;
    let saved = state.bot.save_config(g, cfg, Some(user.user_id)).await?;
    log(&state.bot, LogEntry::new(g, LogCategory::Server, "config_update", format!("Configuration modifiée depuis le dashboard ({what})")).actor(user.user_id)).await;
    Ok(Json((*saved).clone()))
}

/// Import complet de la configuration.
pub async fn put_config(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(body): Json<Value>) -> ApiResult<Json<GuildConfig>> {
    let g = require_guild(&state, &user, &gid).await?;
    let cfg: GuildConfig = serde_json::from_value(body).map_err(|e| ApiError::validation(vec![e.to_string()]))?;
    save(&state, g, &user, cfg, "import complet").await
}

/// Mise à jour d'une section (ex. `security`, `welcome`).
pub async fn put_section(State(state): State<AppState>, user: AuthUser, Path((gid, section)): Path<(String, String)>, Json(body): Json<Value>) -> ApiResult<Json<GuildConfig>> {
    let g = require_guild(&state, &user, &gid).await?;
    if !SECTIONS.contains(&section.as_str()) {
        return Err(ApiError::not_found("Section inconnue"));
    }
    let current = (*state.bot.config(g).await).clone();
    let mut value = serde_json::to_value(&current).map_err(ApiError::internal)?;
    value[section.as_str()] = body;
    let cfg: GuildConfig = serde_json::from_value(value).map_err(|e| ApiError::validation(vec![format!("{section} : {e}")]))?;
    save(&state, g, &user, cfg, &section).await
}

pub async fn reset_config(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<GuildConfig>> {
    let g = require_guild(&state, &user, &gid).await?;
    save(&state, g, &user, GuildConfig::default(), "réinitialisation").await
}
