//! Authentification Discord OAuth2 + sessions sécurisées + contrôle d'accès par serveur.
//!
//! - Jeton de session aléatoire (256 bits) en cookie HttpOnly / SameSite=Lax (Secure configurable) ;
//!   seule son empreinte SHA-256 est stockée en base.
//! - Paramètre `state` OAuth2 vérifié (cookie temporaire) contre les attaques CSRF de connexion.
//! - Les requêtes modifiantes exigent l'en-tête `X-Nexus-Csrf` (impossible à forger cross-origin sans CORS).
//! - Accès à un serveur : créateur du serveur ou permission « Administrateur »,
//!   revérifié auprès de Discord toutes les 5 minutes.

use axum::extract::{FromRef, FromRequestParts, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::{async_trait, Json};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use nexus_core::now;
use nexus_db::SessionRow;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::AppState;

pub const SESSION_COOKIE: &str = "nexus_session";
const STATE_COOKIE: &str = "nexus_oauth_state";
const DISCORD_API: &str = "https://discord.com/api/v10";
const PERM_ADMIN: u64 = 0x8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionGuild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub owner: bool,
    pub permissions: String,
}

impl SessionGuild {
    pub fn can_manage(&self) -> bool {
        let p: u64 = self.permissions.parse().unwrap_or(0);
        // Dashboard réservé au créateur du serveur et aux administrateurs.
        self.owner || p & PERM_ADMIN != 0
    }
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: u64,
    pub username: String,
    pub avatar: Option<String>,
    pub token_hash: String,
    pub access_token: String,
    pub guilds: Vec<SessionGuild>,
    pub guilds_refreshed_at: i64,
}

fn random_token() -> String {
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

fn hash_token(t: &str) -> String {
    hex::encode(Sha256::digest(t.as_bytes()))
}

#[async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app = AppState::from_ref(state);
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar.get(SESSION_COOKIE).map(|c| c.value().to_string()).ok_or_else(ApiError::unauthorized)?;
        if token.len() != 64 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(ApiError::unauthorized());
        }
        let hash = hash_token(&token);
        let row = app.bot.db.get_session(&hash).await?.ok_or_else(ApiError::unauthorized)?;
        Ok(AuthUser {
            user_id: row.user_id as u64,
            username: row.username,
            avatar: row.avatar,
            token_hash: row.token_hash,
            access_token: row.access_token,
            guilds: serde_json::from_str(&row.guilds).unwrap_or_default(),
            guilds_refreshed_at: row.guilds_refreshed_at,
        })
    }
}

fn cookie(state: &AppState, name: &'static str, value: String, max_age_secs: i64) -> Cookie<'static> {
    Cookie::build((name, value))
        .path("/")
        .http_only(true)
        .secure(state.bot.settings.cookie_secure)
        .same_site(SameSite::Lax)
        .max_age(time_duration(max_age_secs))
        .build()
}

fn time_duration(secs: i64) -> time::Duration {
    time::Duration::seconds(secs)
}

// ------------------------------------------------------------------ routes

pub async fn login(State(state): State<AppState>, jar: CookieJar) -> impl IntoResponse {
    let s = &state.bot.settings;
    let oauth_state = random_token();
    let url = format!(
        "https://discord.com/oauth2/authorize?client_id={}&redirect_uri={}&response_type=code&scope=identify%20guilds&state={}&prompt=none",
        s.client_id,
        urlencode(&s.oauth_redirect_uri),
        oauth_state
    );
    (jar.add(cookie(&state, STATE_COOKIE, oauth_state, 600)), Redirect::to(&url))
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

pub async fn callback(State(state): State<AppState>, jar: CookieJar, Query(q): Query<CallbackQuery>) -> Response {
    let front = state.bot.settings.frontend_url.trim_end_matches('/').to_string();
    let fail = |reason: &str| Redirect::to(&format!("{front}/login?error={}", urlencode(reason))).into_response();
    if q.error.is_some() {
        return fail("Connexion annulée");
    }
    let expected = jar.get(STATE_COOKIE).map(|c| c.value().to_string());
    let (Some(code), Some(st)) = (q.code, q.state) else { return fail("Requête invalide") };
    if expected.as_deref() != Some(st.as_str()) || code.len() > 200 {
        return fail("Vérification de sécurité échouée, réessayez");
    }
    match finish_login(&state, &code).await {
        Ok(token) => {
            let ttl = state.bot.settings.session_ttl_hours * 3600;
            let jar = jar.remove(Cookie::build(STATE_COOKIE).path("/").build()).add(cookie(&state, SESSION_COOKIE, token, ttl));
            (jar, Redirect::to(&format!("{front}/"))).into_response()
        }
        Err(e) => {
            tracing::warn!("échec OAuth2 : {}", e.message);
            fail("Connexion Discord impossible")
        }
    }
}

async fn finish_login(state: &AppState, code: &str) -> ApiResult<String> {
    let s = &state.bot.settings;
    let http = &state.bot.http_client;
    let token: TokenResponse = http
        .post(format!("{DISCORD_API}/oauth2/token"))
        .basic_auth(&s.client_id, Some(&s.client_secret))
        .form(&[("grant_type", "authorization_code"), ("code", code), ("redirect_uri", s.oauth_redirect_uri.as_str())])
        .send()
        .await
        .map_err(ApiError::internal)?
        .error_for_status()
        .map_err(|e| ApiError::new(StatusCode::BAD_GATEWAY, e.to_string()))?
        .json()
        .await
        .map_err(ApiError::internal)?;
    let user: DiscordUser = discord_get(state, &token.access_token, "/users/@me").await?;
    let guilds: Vec<SessionGuild> = discord_get(state, &token.access_token, "/users/@me/guilds").await?;
    let session = random_token();
    let t = now();
    state
        .bot
        .db
        .create_session(&SessionRow {
            token_hash: hash_token(&session),
            user_id: user.id.parse().map_err(ApiError::internal)?,
            username: user.global_name.unwrap_or(user.username),
            avatar: user.avatar,
            access_token: token.access_token,
            guilds: serde_json::to_string(&guilds).map_err(ApiError::internal)?,
            guilds_refreshed_at: t,
            expires_at: t + s.session_ttl_hours * 3600,
            created_at: t,
        })
        .await?;
    Ok(session)
}

async fn discord_get<T: serde::de::DeserializeOwned>(state: &AppState, token: &str, path: &str) -> ApiResult<T> {
    let resp = state.bot.http_client.get(format!("{DISCORD_API}{path}")).bearer_auth(token).send().await.map_err(ApiError::internal)?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(ApiError::unauthorized());
    }
    resp.error_for_status().map_err(|e| ApiError::new(StatusCode::BAD_GATEWAY, e.to_string()))?.json().await.map_err(ApiError::internal)
}

pub async fn logout(State(state): State<AppState>, jar: CookieJar, user: AuthUser) -> impl IntoResponse {
    let _ = state.bot.db.delete_session(&user.token_hash).await;
    (jar.remove(Cookie::build(SESSION_COOKIE).path("/").build()), Json(json!({ "ok": true })))
}

pub async fn me(user: AuthUser) -> Json<serde_json::Value> {
    let avatar = user
        .avatar
        .as_ref()
        .map(|a| format!("https://cdn.discordapp.com/avatars/{}/{a}.png?size=128", user.user_id))
        .unwrap_or_else(|| format!("https://cdn.discordapp.com/embed/avatars/{}.png", (user.user_id >> 22) % 6));
    Json(json!({ "id": user.user_id.to_string(), "username": user.username, "avatar": avatar }))
}

/// Liste des serveurs gérables, rafraîchie auprès de Discord si nécessaire.
pub async fn manageable_guilds(state: &AppState, user: &AuthUser) -> ApiResult<Vec<SessionGuild>> {
    let mut guilds = user.guilds.clone();
    if now() - user.guilds_refreshed_at > 300 {
        match discord_get::<Vec<SessionGuild>>(state, &user.access_token, "/users/@me/guilds").await {
            Ok(fresh) => {
                let _ = state.bot.db.update_session_guilds(&user.token_hash, &serde_json::to_string(&fresh).unwrap_or_default()).await;
                guilds = fresh;
            }
            Err(e) if e.status == StatusCode::UNAUTHORIZED => {
                let _ = state.bot.db.delete_session(&user.token_hash).await;
                return Err(ApiError::unauthorized());
            }
            Err(e) => tracing::warn!("rafraîchissement des serveurs : {}", e.message),
        }
    }
    Ok(guilds.into_iter().filter(|g| g.can_manage()).collect())
}

/// Vérifie que l'utilisateur peut gérer le serveur et que le bot y est présent.
pub async fn require_guild(state: &AppState, user: &AuthUser, guild_id: &str) -> ApiResult<u64> {
    let gid: u64 = guild_id.parse().map_err(|_| ApiError::bad_request("Identifiant de serveur invalide"))?;
    let guilds = manageable_guilds(state, user).await?;
    if !guilds.iter().any(|g| g.id == guild_id) {
        return Err(ApiError::forbidden("Accès réservé au créateur du serveur et aux administrateurs"));
    }
    let present = state.bot.discord.get().map(|d| d.cache.guild(serenity::all::GuildId::new(gid)).is_some()).unwrap_or(false);
    if !present {
        return Err(ApiError::not_found("Le Cartel n'est pas présent sur ce serveur"));
    }
    Ok(gid)
}

// ------------------------------------------------------------------ anti-CSRF

pub async fn csrf_guard(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let m = req.method().clone();
    if m != Method::GET && m != Method::HEAD && m != Method::OPTIONS {
        let has_header = req.headers().get("x-nexus-csrf").map(|v| v == "1").unwrap_or(false);
        let origin_ok = match req.headers().get("origin").and_then(|o| o.to_str().ok()) {
            None => true,
            Some(o) => {
                let front = state.bot.settings.frontend_url.trim_end_matches('/');
                let own = format!("http://{}", state.bot.settings.bind_addr);
                o == front || o == own
            }
        };
        if !has_header || !origin_ok {
            return ApiError::forbidden("Requête refusée (protection CSRF)").into_response();
        }
    }
    next.run(req).await
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manage_permission() {
        let g = |owner, perms: &str| SessionGuild { id: "1".into(), name: "x".into(), icon: None, owner, permissions: perms.into() };
        assert!(g(true, "0").can_manage());
        assert!(g(false, "8").can_manage());
        assert!(!g(false, "32").can_manage(), "Gérer le serveur seul ne suffit pas");
        assert!(!g(false, "2048").can_manage());
    }

    #[test]
    fn encode() {
        assert_eq!(urlencode("http://a.b/c?d=e"), "http%3A%2F%2Fa.b%2Fc%3Fd%3De");
    }
}
