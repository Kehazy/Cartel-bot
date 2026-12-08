//! Le Cartel : cœur Discord (serenity).

pub mod commands;
pub mod handler;
pub mod modules;
pub mod template;
pub mod util;

use anyhow::Result;
use dashmap::{DashMap, DashSet};
use nexus_core::{EventBus, GuildConfig, Settings};
use nexus_db::Db;
use serenity::all::{Cache, CacheHttp, Client, GatewayIntents, Http};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

pub use modules::giveaways;
pub use modules::moderation;

/// Accès HTTP + cache Discord, partagé entre le bot et l'API du dashboard.
#[derive(Clone)]
pub struct Discord {
    pub http: Arc<Http>,
    pub cache: Arc<Cache>,
}

impl CacheHttp for Discord {
    fn http(&self) -> &Http {
        &self.http
    }
    fn cache(&self) -> Option<&Arc<Cache>> {
        Some(&self.cache)
    }
}

impl AsRef<Http> for Discord {
    fn as_ref(&self) -> &Http {
        &self.http
    }
}

impl AsRef<Cache> for Discord {
    fn as_ref(&self) -> &Cache {
        &self.cache
    }
}

pub struct BotState {
    pub db: Db,
    pub settings: Settings,
    pub bus: EventBus,
    configs: DashMap<u64, Arc<GuildConfig>>,
    pub trackers: modules::security::Trackers,
    pub phishing: modules::phishing::PhishingDb,
    pub discord: OnceLock<Discord>,
    pub http_client: reqwest::Client,
    /// Compteurs de messages en mémoire, vidés périodiquement en base.
    pub message_counter: DashMap<u64, i64>,
    /// Giveaways dont l'embed doit être rafraîchi (nombre de participants).
    pub giveaway_dirty: DashSet<i64>,
    /// Serveurs dont le compteur de membres doit être mis à jour.
    pub counter_dirty: DashSet<u64>,
    pub scheduler_started: AtomicBool,
    pub started_at: i64,
}

impl BotState {
    pub fn new(db: Db, settings: Settings, bus: EventBus) -> Arc<Self> {
        let phishing = modules::phishing::PhishingDb::load(&settings.phishing_list_path);
        Arc::new(Self {
            db,
            settings,
            bus,
            configs: DashMap::new(),
            trackers: Default::default(),
            phishing,
            discord: OnceLock::new(),
            http_client: reqwest::Client::builder()
                .user_agent("NexusBot (https://github.com, 1.0)")
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .expect("client HTTP"),
            message_counter: DashMap::new(),
            giveaway_dirty: DashSet::new(),
            counter_dirty: DashSet::new(),
            scheduler_started: AtomicBool::new(false),
            started_at: nexus_core::now(),
        })
    }

    /// Accès Discord (initialisé avant le démarrage du client).
    pub fn d(&self) -> &Discord {
        self.discord.get().expect("client Discord non initialisé")
    }

    /// Configuration d'un serveur (mise en cache mémoire).
    pub async fn config(&self, guild_id: u64) -> Arc<GuildConfig> {
        if let Some(c) = self.configs.get(&guild_id) {
            return c.clone();
        }
        let cfg = match self.db.get_config(guild_id as i64).await {
            Ok(c) => Arc::new(c),
            Err(e) => {
                tracing::error!("lecture configuration {guild_id} : {e:#}");
                return Arc::new(GuildConfig::default());
            }
        };
        self.configs.insert(guild_id, cfg.clone());
        cfg
    }

    pub async fn save_config(&self, guild_id: u64, cfg: GuildConfig, by: Option<u64>) -> Result<Arc<GuildConfig>> {
        self.db.save_config(guild_id as i64, &cfg, by.map(|b| b as i64)).await?;
        let cfg = Arc::new(cfg);
        self.configs.insert(guild_id, cfg.clone());
        self.counter_dirty.insert(guild_id);
        Ok(cfg)
    }
}

pub fn intents() -> GatewayIntents {
    GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MEMBERS
        | GatewayIntents::GUILD_MODERATION
        | GatewayIntents::GUILD_WEBHOOKS
        | GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::GUILD_MESSAGE_REACTIONS
        | GatewayIntents::MESSAGE_CONTENT
}

/// Construit le client Discord et initialise l'accès partagé HTTP/cache.
pub async fn build_client(state: Arc<BotState>) -> Result<Client> {
    let client = Client::builder(&state.settings.discord_token, intents())
        .event_handler(handler::Handler { state: state.clone() })
        .await?;
    let _ = state.discord.set(Discord { http: client.http.clone(), cache: client.cache.clone() });
    Ok(client)
}
