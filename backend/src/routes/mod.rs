pub mod channels;
pub mod community;
pub mod giveaways;
pub mod guilds;
pub mod logs;
pub mod moderation;
pub mod security;

use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde_json::json;

use crate::{auth, AppState};

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok", "name": "Le Cartel", "version": env!("CARGO_PKG_VERSION") }))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/auth/login", get(auth::login))
        .route("/auth/callback", get(auth::callback))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/guilds", get(guilds::list))
        .route("/guilds/:gid/overview", get(guilds::overview))
        .route("/guilds/:gid/meta", get(guilds::meta))
        .route("/guilds/:gid/stats", get(guilds::stats))
        .route("/guilds/:gid/users", post(guilds::resolve_users))
        .route("/guilds/:gid/members/search", get(guilds::search_members))
        .route("/guilds/:gid/config", get(guilds::get_config).put(guilds::put_config))
        .route("/guilds/:gid/config/reset", post(guilds::reset_config))
        .route("/guilds/:gid/config/:section", put(guilds::put_section))
        // Sécurité
        .route("/guilds/:gid/security/status", get(security::status))
        .route("/guilds/:gid/security/lockdown", post(security::lockdown))
        .route("/guilds/:gid/security/quarantines", get(security::quarantines))
        .route("/guilds/:gid/security/quarantines/:uid/release", post(security::release))
        .route("/guilds/:gid/security/honeypot", get(security::honeypot_hits))
        // Modération
        .route("/guilds/:gid/moderation/sanctions", get(moderation::sanctions))
        .route("/guilds/:gid/moderation/sanctions/:id/revoke", post(moderation::revoke))
        .route("/guilds/:gid/moderation/action", post(moderation::action))
        .route("/guilds/:gid/moderation/bans", get(moderation::bans))
        .route("/guilds/:gid/moderation/channels/:cid/lock", post(moderation::lock_channel))
        .route("/guilds/:gid/moderation/channels/:cid/purge", post(moderation::purge_channel))
        // Giveaways
        .route("/guilds/:gid/giveaways", get(giveaways::list).post(giveaways::create))
        .route("/guilds/:gid/giveaways/:id", get(giveaways::detail).delete(giveaways::remove))
        .route("/guilds/:gid/giveaways/:id/end", post(giveaways::end))
        .route("/guilds/:gid/giveaways/:id/reroll", post(giveaways::reroll))
        // Boosts / bienvenue
        .route("/guilds/:gid/boosters", get(community::boosters))
        .route("/guilds/:gid/boost/test", post(community::boost_test))
        .route("/guilds/:gid/welcome/preview.png", get(community::welcome_preview))
        .route("/guilds/:gid/welcome/test", post(community::welcome_test))
        // Tickets
        .route("/guilds/:gid/tickets", get(community::tickets))
        .route("/guilds/:gid/tickets/panel", post(community::ticket_panel))
        .route("/guilds/:gid/tickets/:id", get(community::ticket_detail))
        .route("/guilds/:gid/tickets/:id/close", post(community::ticket_close))
        // Automatisations
        .route("/guilds/:gid/autoresponders", get(community::autoresponders).post(community::create_autoresponder))
        .route("/guilds/:gid/autoresponders/:id", put(community::update_autoresponder).delete(community::delete_autoresponder))
        .route("/guilds/:gid/scheduled", get(community::scheduled).post(community::create_scheduled))
        .route("/guilds/:gid/scheduled/:id", put(community::update_scheduled).delete(community::delete_scheduled))
        .route("/guilds/:gid/suggestions", get(community::suggestions))
        .route("/guilds/:gid/suggestions/:id/review", post(community::review_suggestion))
        .route("/guilds/:gid/levels", get(community::levels).delete(community::reset_levels))
        .route("/guilds/:gid/levels/:uid", delete(community::reset_user_level))
        // Journaux & temps réel
        .route("/guilds/:gid/channels/:cid/permissions", get(channels::permissions))
        .route("/guilds/:gid/channels/:cid/permissions/:kind/:id", put(channels::set_overwrite).delete(channels::delete_overwrite))
        .route("/guilds/:gid/verification/setup", post(channels::verification_setup))
        .route("/guilds/:gid/verification/panel", post(channels::verification_panel))
        .route("/guilds/:gid/verification/unrestrict", post(channels::verification_unrestrict))
        .route("/guilds/:gid/security/recommended", post(channels::recommended_security))
        .route("/guilds/:gid/security/honeypot/warning", post(channels::honeypot_warning))
        .route("/guilds/:gid/logs", get(logs::list))
        .route("/guilds/:gid/ws", get(logs::ws))
}
