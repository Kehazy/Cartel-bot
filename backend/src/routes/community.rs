use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum::Json;
use nexus_bot::modules::{autoresponder, notifications, suggestions as sugg, tickets as tk, welcome_image};
use nexus_bot::util::{avatar_png, vars_for};
use serde::Deserialize;
use serde_json::{json, Value};
use serenity::all::{ChannelId, GuildId, UserId};

use crate::auth::{require_guild, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::AppState;

fn parse_id(s: &str, what: &str) -> ApiResult<u64> {
    s.trim().parse::<u64>().ok().filter(|v| *v > 0).ok_or_else(|| ApiError::bad_request(format!("{what} invalide")))
}

fn ensure_channel(state: &AppState, g: u64, channel: u64) -> ApiResult<()> {
    let ok = state.bot.d().cache.guild(GuildId::new(g)).map(|gg| gg.channels.contains_key(&ChannelId::new(channel))).unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(ApiError::bad_request("Ce salon n'appartient pas au serveur"))
    }
}

// ------------------------------------------------------------------ boosts

pub async fn boosters(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let d = state.bot.d();
    let gid_ = GuildId::new(g);
    let mut boosters = Vec::new();
    let mut after: Option<UserId> = None;
    for _ in 0..10 {
        let page = gid_.members(&d.http, Some(1000), after).await.map_err(ApiError::internal)?;
        if page.is_empty() {
            break;
        }
        after = page.last().map(|m| m.user.id);
        for m in &page {
            if let Some(since) = m.premium_since {
                boosters.push(json!({
                    "id": m.user.id.to_string(),
                    "username": m.user.name,
                    "display_name": m.nick.clone().or(m.user.global_name.clone()).unwrap_or(m.user.name.clone()),
                    "avatar": avatar_png(&m.user),
                    "since": since.unix_timestamp(),
                }));
            }
        }
        if page.len() < 1000 {
            break;
        }
    }
    boosters.sort_by_key(|b| b["since"].as_i64().unwrap_or(0));
    let (count, tier) = d.cache.guild(gid_).map(|gg| (gg.premium_subscription_count.unwrap_or(0), u8::from(gg.premium_tier))).unwrap_or((0, 0));
    Ok(Json(json!({ "boosters": boosters, "boost_count": count, "tier": tier })))
}

/// Envoie un exemple de notification de boost (avec l'utilisateur connecté).
pub async fn boost_test(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let cfg = state.bot.config(g).await;
    let ch = cfg.boost.channel.ok_or_else(|| ApiError::bad_request("Aucun salon de notification configuré"))?;
    let d = state.bot.d();
    let u = d.http.get_user(UserId::new(user.user_id)).await.map_err(ApiError::internal)?;
    let vars = vars_for(d, GuildId::new(g), &u);
    ChannelId::new(ch.0)
        .send_message(d, notifications::boost_message(&cfg, &u, &vars).content("🧪 *Test de notification de boost*"))
        .await
        .map_err(|e| ApiError::bad_request(format!("Envoi impossible : {e}")))?;
    Ok(Json(json!({ "ok": true })))
}

// ------------------------------------------------------------------ bienvenue

/// Aperçu PNG de l'image de bienvenue avec la configuration enregistrée et l'utilisateur connecté.
pub async fn welcome_preview(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<impl IntoResponse> {
    let g = require_guild(&state, &user, &gid).await?;
    let cfg = state.bot.config(g).await;
    let d = state.bot.d();
    let u = d.http.get_user(UserId::new(user.user_id)).await.map_err(ApiError::internal)?;
    let vars = vars_for(d, GuildId::new(g), &u);
    let png = welcome_image::generate(&state.bot.http_client, &cfg.welcome.image, &vars, &avatar_png(&u), state.bot.settings.welcome_font_path.as_deref())
        .await
        .map_err(ApiError::internal)?;
    Ok(([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "no-store")], png))
}

pub async fn welcome_test(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let cfg = state.bot.config(g).await;
    let ch = cfg.welcome.channel.ok_or_else(|| ApiError::bad_request("Aucun salon de bienvenue configuré"))?;
    let d = state.bot.d();
    let u = d.http.get_user(UserId::new(user.user_id)).await.map_err(ApiError::internal)?;
    let vars = vars_for(d, GuildId::new(g), &u);
    let msg = notifications::build_welcome_message(&state.bot, &cfg, &u, &vars).await.map_err(ApiError::internal)?;
    ChannelId::new(ch.0).send_message(d, msg).await.map_err(|e| ApiError::bad_request(format!("Envoi impossible : {e}")))?;
    Ok(Json(json!({ "ok": true })))
}

// ------------------------------------------------------------------ tickets

#[derive(Deserialize)]
pub struct TicketQuery {
    status: Option<String>,
}

pub async fn tickets(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Query(q): Query<TicketQuery>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let status = q.status.as_deref().filter(|s| *s == "open" || *s == "closed");
    let mut rows = state.bot.db.list_tickets(g as i64, status, 100).await?;
    for r in rows.iter_mut() {
        r.transcript = None; // allège la liste, la transcription est servie par le détail
    }
    Ok(Json(json!(rows)))
}

pub async fn ticket_detail(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let t = state.bot.db.get_ticket(g as i64, id).await?.ok_or_else(|| ApiError::not_found("Ticket introuvable"))?;
    Ok(Json(json!(t)))
}

#[derive(Deserialize)]
pub struct PanelBody {
    channel_id: String,
}

pub async fn ticket_panel(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(b): Json<PanelBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let ch = parse_id(&b.channel_id, "Salon")?;
    ensure_channel(&state, g, ch)?;
    tk::send_panel(&state.bot, g, ch).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn ticket_close(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    tk::close(&state.bot, g, id, user.user_id).await?;
    Ok(Json(json!({ "ok": true })))
}

// ------------------------------------------------------------------ réponses automatiques

#[derive(Deserialize)]
pub struct AutoresponderBody {
    trigger: String,
    match_type: String,
    response: String,
    reply: Option<bool>,
    enabled: Option<bool>,
}

impl AutoresponderBody {
    fn validate(&self) -> ApiResult<()> {
        let t = self.trigger.trim();
        if t.is_empty() || t.chars().count() > 200 {
            return Err(ApiError::bad_request("Le déclencheur doit faire entre 1 et 200 caractères"));
        }
        if self.response.trim().is_empty() || self.response.chars().count() > 2000 {
            return Err(ApiError::bad_request("La réponse doit faire entre 1 et 2000 caractères"));
        }
        autoresponder::validate_pattern(&self.match_type, t)?;
        Ok(())
    }
}

pub async fn autoresponders(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    Ok(Json(json!(state.bot.db.list_autoresponders(g as i64).await?)))
}

pub async fn create_autoresponder(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(b): Json<AutoresponderBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    b.validate()?;
    if state.bot.db.list_autoresponders(g as i64).await?.len() >= 100 {
        return Err(ApiError::bad_request("100 réponses automatiques maximum"));
    }
    let row = state.bot.db.create_autoresponder(g as i64, b.trigger.trim(), &b.match_type, &b.response, b.reply.unwrap_or(true), b.enabled.unwrap_or(true)).await?;
    autoresponder::invalidate(g);
    Ok(Json(json!(row)))
}

pub async fn update_autoresponder(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>, Json(b): Json<AutoresponderBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    b.validate()?;
    let row = state
        .bot
        .db
        .update_autoresponder(g as i64, id, b.trigger.trim(), &b.match_type, &b.response, b.reply.unwrap_or(true), b.enabled.unwrap_or(true))
        .await?
        .ok_or_else(|| ApiError::not_found("Réponse introuvable"))?;
    autoresponder::invalidate(g);
    Ok(Json(json!(row)))
}

pub async fn delete_autoresponder(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    if !state.bot.db.delete_autoresponder(g as i64, id).await? {
        return Err(ApiError::not_found("Réponse introuvable"));
    }
    autoresponder::invalidate(g);
    Ok(Json(json!({ "ok": true })))
}

// ------------------------------------------------------------------ messages programmés

#[derive(Deserialize)]
pub struct ScheduledBody {
    channel_id: String,
    content: Option<String>,
    embed_title: Option<String>,
    embed_description: Option<String>,
    embed_color: Option<String>,
    next_run: i64,
    interval_minutes: Option<i64>,
    enabled: Option<bool>,
}

async fn save_scheduled(state: &AppState, g: u64, id: Option<i64>, b: ScheduledBody) -> ApiResult<Json<Value>> {
    let ch = parse_id(&b.channel_id, "Salon")?;
    ensure_channel(state, g, ch)?;
    let content = b.content.unwrap_or_default();
    let title = b.embed_title.unwrap_or_default();
    let desc = b.embed_description.unwrap_or_default();
    let color = b.embed_color.unwrap_or_else(|| "#8b5cf6".into());
    if content.trim().is_empty() && title.trim().is_empty() && desc.trim().is_empty() {
        return Err(ApiError::bad_request("Le message est vide"));
    }
    if content.chars().count() > 2000 || title.chars().count() > 256 || desc.chars().count() > 4000 {
        return Err(ApiError::bad_request("Message trop long"));
    }
    let interval = b.interval_minutes.unwrap_or(0);
    if interval != 0 && !(5..=525_600).contains(&interval) {
        return Err(ApiError::bad_request("Intervalle entre 5 minutes et 1 an (0 = envoi unique)"));
    }
    let now = nexus_core::now();
    if b.next_run < now - 60 && id.is_none() {
        return Err(ApiError::bad_request("La date d'envoi est dans le passé"));
    }
    let row = state
        .bot
        .db
        .upsert_scheduled(id, g as i64, ch as i64, &content, &title, &desc, &color, b.next_run.max(now), interval, b.enabled.unwrap_or(true))
        .await?
        .ok_or_else(|| ApiError::not_found("Message introuvable"))?;
    Ok(Json(json!(row)))
}

pub async fn scheduled(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    Ok(Json(json!(state.bot.db.list_scheduled(g as i64).await?)))
}

pub async fn create_scheduled(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Json(b): Json<ScheduledBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    if state.bot.db.list_scheduled(g as i64).await?.len() >= 50 {
        return Err(ApiError::bad_request("50 messages programmés maximum"));
    }
    save_scheduled(&state, g, None, b).await
}

pub async fn update_scheduled(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>, Json(b): Json<ScheduledBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    save_scheduled(&state, g, Some(id), b).await
}

pub async fn delete_scheduled(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    if !state.bot.db.delete_scheduled(g as i64, id).await? {
        return Err(ApiError::not_found("Message introuvable"));
    }
    Ok(Json(json!({ "ok": true })))
}

// ------------------------------------------------------------------ suggestions

pub async fn suggestions(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    Ok(Json(json!(state.bot.db.list_suggestions(g as i64, 100).await?)))
}

#[derive(Deserialize)]
pub struct ReviewBody {
    status: String,
    note: Option<String>,
}

pub async fn review_suggestion(State(state): State<AppState>, user: AuthUser, Path((gid, id)): Path<(String, i64)>, Json(b): Json<ReviewBody>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let row = sugg::review(&state.bot, g, id, &b.status, user.user_id, b.note.as_deref().unwrap_or("")).await?;
    Ok(Json(json!(row)))
}

// ------------------------------------------------------------------ niveaux

#[derive(Deserialize)]
pub struct PageQuery {
    page: Option<i64>,
}

pub async fn levels(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>, Query(q): Query<PageQuery>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let page = q.page.unwrap_or(0).clamp(0, 1000);
    let rows = state.bot.db.leaderboard(g as i64, 50, page * 50).await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            let (_, into) = nexus_bot::modules::levels::level_from_xp(r.xp);
            let mut v = json!(r);
            v["xp_into_level"] = json!(into);
            v["xp_for_next"] = json!(nexus_bot::modules::levels::xp_for_next(r.level));
            v
        })
        .collect();
    Ok(Json(json!(out)))
}

pub async fn reset_levels(State(state): State<AppState>, user: AuthUser, Path(gid): Path<String>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let n = state.bot.db.reset_levels(g as i64, None).await?;
    Ok(Json(json!({ "deleted": n })))
}

pub async fn reset_user_level(State(state): State<AppState>, user: AuthUser, Path((gid, uid)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let g = require_guild(&state, &user, &gid).await?;
    let u = parse_id(&uid, "Utilisateur")?;
    let n = state.bot.db.reset_levels(g as i64, Some(u as i64)).await?;
    Ok(Json(json!({ "deleted": n })))
}
