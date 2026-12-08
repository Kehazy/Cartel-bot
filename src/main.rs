//! NEXUS BOT — point d'entrée : charge la configuration, la base, démarre le bot Discord
//! et l'API/dashboard dans le même processus (ils partagent le cache et le client HTTP Discord).

use anyhow::{Context, Result};
use nexus_core::{EventBus, Settings};
use nexus_db::Db;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,serenity=warn,tower_http=warn,sqlx=warn")))
        .init();

    let settings = Settings::from_env()?;
    tracing::info!("démarrage du Cartel v{} ({settings:?})", env!("CARGO_PKG_VERSION"));

    let db = Db::connect(&settings.database_url).await.context("connexion à la base de données")?;
    let state = nexus_bot::BotState::new(db, settings, EventBus::new());
    let mut client = nexus_bot::build_client(state.clone()).await.context("création du client Discord")?;
    let shards = client.shard_manager.clone();

    let api = tokio::spawn(nexus_backend::serve(state.clone()));
    let bot = tokio::spawn(async move { client.start_autosharded().await });

    tokio::select! {
        r = api => {
            r??;
        }
        r = bot => {
            r?.context("connexion à Discord (token invalide ou intents privilégiés désactivés ?)")?;
        }
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("arrêt demandé, fermeture des connexions…");
            shards.shutdown_all().await;
            nexus_bot::modules::stats::flush_messages(&state).await;
        }
    }
    Ok(())
}
