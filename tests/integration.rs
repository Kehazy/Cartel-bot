//! Tests d'intégration : base de données (SQLite en mémoire) et sécurité de l'API HTTP.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use nexus_core::{EventBus, GuildConfig, Settings, Sf};
use nexus_db::{Db, LevelRow, NewGiveaway};
use tower::ServiceExt;

async fn db() -> Db {
    Db::connect("sqlite::memory:").await.expect("base en mémoire")
}

fn settings() -> Settings {
    std::env::set_var("DISCORD_TOKEN", "test-token");
    std::env::set_var("DISCORD_CLIENT_ID", "123");
    std::env::set_var("DISCORD_CLIENT_SECRET", "secret");
    std::env::set_var("STATIC_DIR", "tests/fixtures");
    Settings::from_env().expect("settings")
}

#[tokio::test]
async fn config_roundtrip() {
    let db = db().await;
    let mut cfg = GuildConfig::default();
    cfg.welcome.enabled = true;
    cfg.welcome.channel = Some(Sf(42));
    cfg.security.blacklist_users.push(Sf(7));
    db.save_config(1, &cfg, Some(9)).await.unwrap();
    let loaded = db.get_config(1).await.unwrap();
    assert!(loaded.welcome.enabled);
    assert_eq!(loaded.welcome.channel, Some(Sf(42)));
    assert_eq!(loaded.security.blacklist_users, vec![Sf(7)]);
    // Serveur inconnu : configuration par défaut
    assert!(!db.get_config(2).await.unwrap().welcome.enabled);
}

#[tokio::test]
async fn sanctions_and_warn_count() {
    let db = db().await;
    for _ in 0..3 {
        db.add_sanction(1, 10, 99, "warn", "test", None, "command").await.unwrap();
    }
    db.add_sanction(1, 10, 99, "ban", "test", None, "command").await.unwrap();
    assert_eq!(db.active_warn_count(1, 10, 30).await.unwrap(), 3);
    let list = db.list_sanctions(1, Some(10), Some("warn"), None, 50).await.unwrap();
    assert_eq!(list.len(), 3);
    assert!(db.set_sanction_active(1, list[0].id, false).await.unwrap());
    assert_eq!(db.active_warn_count(1, 10, 30).await.unwrap(), 2);
    // Isolation entre serveurs
    assert!(!db.set_sanction_active(2, list[1].id, false).await.unwrap());
}

#[tokio::test]
async fn giveaway_lifecycle_and_verifiable_draw() {
    let db = db().await;
    let (seed, commitment) = nexus_bot::giveaways::new_seed();
    let g = db
        .create_giveaway(&NewGiveaway {
            guild_id: 1,
            channel_id: 2,
            host_id: 3,
            prize: "Nitro".into(),
            description: String::new(),
            winners_count: 2,
            required_role_id: None,
            min_account_age_days: 0,
            min_level: 0,
            seed: seed.clone(),
            commitment: commitment.clone(),
            ends_at: 0,
        })
        .await
        .unwrap();
    assert!(g.public_seed().is_none(), "la graine reste secrète pendant le giveaway");
    for u in [30, 10, 20, 40] {
        assert!(db.toggle_entry(g.id, u).await.unwrap());
    }
    assert!(!db.toggle_entry(g.id, 40).await.unwrap(), "second clic = désinscription");
    let entries = db.giveaway_entries(g.id).await.unwrap();
    assert_eq!(entries, vec![10, 20, 30]);
    assert_eq!(db.due_giveaways().await.unwrap().len(), 1);
    let winners = nexus_bot::giveaways::draw(&seed, &entries, 2, 0);
    assert!(db.finish_giveaway(g.id, &winners, "ended").await.unwrap());
    assert!(!db.finish_giveaway(g.id, &winners, "ended").await.unwrap(), "pas de double tirage");
    let done = db.get_giveaway(g.id).await.unwrap().unwrap();
    assert_eq!(done.public_seed(), Some(seed.as_str()));
    assert_eq!(done.winner_ids(), winners);
    assert!(nexus_bot::giveaways::verify_commitment(&seed, &commitment));
}

#[tokio::test]
async fn suggestions_votes() {
    let db = db().await;
    let s = db.create_suggestion(1, 2, 3, "Ajouter un salon musique").await.unwrap();
    let r = db.vote_suggestion(s.id, 10, 1).await.unwrap();
    assert_eq!((r.upvotes, r.downvotes), (1, 0));
    let r = db.vote_suggestion(s.id, 10, -1).await.unwrap();
    assert_eq!((r.upvotes, r.downvotes), (0, 1), "changement de vote");
    let r = db.vote_suggestion(s.id, 10, -1).await.unwrap();
    assert_eq!((r.upvotes, r.downvotes), (0, 0), "même vote = retrait");
}

#[tokio::test]
async fn levels_and_stats() {
    let db = db().await;
    db.upsert_level(&LevelRow { guild_id: 1, user_id: 5, xp: 500, level: 3, messages: 20, last_xp_at: 0 }).await.unwrap();
    db.upsert_level(&LevelRow { guild_id: 1, user_id: 6, xp: 100, level: 1, messages: 5, last_xp_at: 0 }).await.unwrap();
    let lb = db.leaderboard(1, 10, 0).await.unwrap();
    assert_eq!(lb[0].user_id, 5);
    assert_eq!(db.rank_of(1, 100).await.unwrap(), 2);
    db.incr_stat(1, "2026-01-01", nexus_db::StatField::Joins, 2).await.unwrap();
    db.incr_stat(1, "2026-01-01", nexus_db::StatField::Joins, 1).await.unwrap();
    let st = db.stats_since(1, "2026-01-01").await.unwrap();
    assert_eq!(st[0].joins, 3);
}

#[tokio::test]
async fn scheduled_messages_reschedule() {
    let db = db().await;
    let row = db.upsert_scheduled(None, 1, 2, "hello", "", "", "#fff", 0, 60, true).await.unwrap().unwrap();
    assert_eq!(db.due_scheduled().await.unwrap().len(), 1);
    db.mark_scheduled_run(&row).await.unwrap();
    assert!(db.due_scheduled().await.unwrap().is_empty(), "reprogrammé dans le futur");
    let once = db.upsert_scheduled(None, 1, 2, "once", "", "", "#fff", 0, 0, true).await.unwrap().unwrap();
    db.mark_scheduled_run(&once).await.unwrap();
    let all = db.list_scheduled(1).await.unwrap();
    assert!(!all.iter().find(|r| r.id == once.id).unwrap().enabled, "envoi unique désactivé");
}

async fn app() -> axum::Router {
    let bot = nexus_bot::BotState::new(db().await, settings(), EventBus::new());
    nexus_backend::router(nexus_backend::AppState::new(bot))
}

async fn call(app: axum::Router, req: Request<Body>) -> StatusCode {
    app.oneshot(req).await.unwrap().status()
}

#[tokio::test]
async fn api_security() {
    let app = app().await;
    assert_eq!(call(app.clone(), Request::get("/api/health").body(Body::empty()).unwrap()).await, StatusCode::OK);
    // SPA : une route du dashboard renvoie index.html, avec les en-têtes de sécurité
    let spa = app.clone().oneshot(Request::get("/guild/123/overview").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(spa.status(), StatusCode::OK);
    assert!(spa.headers()["content-security-policy"].to_str().unwrap().contains("frame-ancestors 'none'"));
    assert_eq!(spa.headers()["x-content-type-options"], "nosniff");
    // Sans session : 401
    assert_eq!(call(app.clone(), Request::get("/api/guilds").body(Body::empty()).unwrap()).await, StatusCode::UNAUTHORIZED);
    // Jeton de session forgé : 401
    let forged = Request::get("/api/guilds").header("cookie", format!("nexus_session={}", "a".repeat(64))).body(Body::empty()).unwrap();
    assert_eq!(call(app.clone(), forged).await, StatusCode::UNAUTHORIZED);
    // Requête modifiante sans en-tête anti-CSRF : 403
    let no_csrf = Request::post("/api/auth/logout").body(Body::empty()).unwrap();
    assert_eq!(call(app.clone(), no_csrf).await, StatusCode::FORBIDDEN);
    // Origine étrangère : 403
    let evil = Request::put("/api/guilds/1/config/welcome")
        .header("x-nexus-csrf", "1")
        .header("origin", "https://evil.example")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(call(app.clone(), evil).await, StatusCode::FORBIDDEN);
    // Avec en-tête mais sans session : 401
    let unauth = Request::post("/api/auth/logout").header("x-nexus-csrf", "1").body(Body::empty()).unwrap();
    assert_eq!(call(app.clone(), unauth).await, StatusCode::UNAUTHORIZED);
    // Redirection OAuth2 avec paramètre state
    let resp = app.clone().oneshot(Request::get("/api/auth/login").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let loc = resp.headers()["location"].to_str().unwrap();
    assert!(loc.starts_with("https://discord.com/oauth2/authorize") && loc.contains("state="));
    assert!(resp.headers()["set-cookie"].to_str().unwrap().contains("HttpOnly"));
    // Callback avec state invalide : refus
    let bad = app.oneshot(Request::get("/api/auth/callback?code=x&state=y").body(Body::empty()).unwrap()).await.unwrap();
    assert!(bad.headers()["location"].to_str().unwrap().contains("/login?error="));
}
