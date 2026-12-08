use anyhow::{bail, Context, Result};
use std::fmt;

/// Configuration globale lue depuis les variables d'environnement (.env).
/// Le token n'est jamais affiché : `Debug` est implémenté manuellement.
#[derive(Clone)]
pub struct Settings {
    pub discord_token: String,
    pub client_id: String,
    pub client_secret: String,
    pub oauth_redirect_uri: String,
    pub database_url: String,
    pub bind_addr: String,
    pub frontend_url: String,
    pub static_dir: String,
    pub cookie_secure: bool,
    pub session_ttl_hours: i64,
    pub welcome_font_path: Option<String>,
    pub phishing_list_path: String,
    pub register_commands_guild: Option<u64>,
    pub rate_limit_per_minute: u32,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Settings {
    pub fn from_env() -> Result<Self> {
        let discord_token = var("DISCORD_TOKEN").context("DISCORD_TOKEN manquant dans .env")?;
        let client_id = var("DISCORD_CLIENT_ID").context("DISCORD_CLIENT_ID manquant dans .env")?;
        let client_secret =
            var("DISCORD_CLIENT_SECRET").context("DISCORD_CLIENT_SECRET manquant dans .env")?;
        if discord_token.contains("CHANGE_ME") || client_secret.contains("CHANGE_ME") {
            bail!("Renseignez les vraies valeurs DISCORD_* dans le fichier .env");
        }
        let bind_addr = var("BIND_ADDR").unwrap_or_else(|| "127.0.0.1:8080".into());
        Ok(Self {
            oauth_redirect_uri: var("OAUTH_REDIRECT_URI")
                .unwrap_or_else(|| format!("http://{bind_addr}/api/auth/callback")),
            database_url: var("DATABASE_URL").unwrap_or_else(|| "sqlite://data/nexus.db".into()),
            frontend_url: var("FRONTEND_URL").unwrap_or_else(|| format!("http://{bind_addr}")),
            static_dir: var("STATIC_DIR").unwrap_or_else(|| "frontend/dist".into()),
            cookie_secure: var("COOKIE_SECURE").map(|v| v == "true" || v == "1").unwrap_or(false),
            session_ttl_hours: var("SESSION_TTL_HOURS").and_then(|v| v.parse().ok()).unwrap_or(168),
            welcome_font_path: var("WELCOME_FONT_PATH"),
            phishing_list_path: var("PHISHING_LIST_PATH")
                .unwrap_or_else(|| "config/phishing_domains.txt".into()),
            register_commands_guild: var("DEV_GUILD_ID").and_then(|v| v.parse().ok()),
            rate_limit_per_minute: var("RATE_LIMIT_PER_MINUTE").and_then(|v| v.parse().ok()).unwrap_or(120),
            bind_addr,
            discord_token,
            client_id,
            client_secret,
        })
    }

    pub fn invite_url(&self, guild_id: Option<u64>) -> String {
        // Permissions : Administrator non requis, on demande le strict nécessaire.
        let perms: u64 = 0x2 // kick
            | 0x4 // ban
            | 0x10 // manage channels
            | 0x20 // manage guild
            | 0x40 // add reactions
            | 0x80 // view audit log
            | 0x400 // view channel
            | 0x800 // send messages
            | 0x2000 // manage messages
            | 0x4000 // embed links
            | 0x8000 // attach files
            | 0x10000 // read history
            | 0x20000 // mention everyone (pour les alertes de rôle)
            | 0x8000000 // manage nicknames
            | 0x10000000 // manage roles
            | 0x20000000 // manage webhooks
            | 0x10000000000 // moderate members (timeout)
            // Permissions nécessaires pour pouvoir les accorder dans les salons depuis le panel
            // (Discord n'autorise un bot à accorder que ce qu'il possède lui-même).
            | 0x1 // create invite
            | 0x100 // priority speaker
            | 0x200 // stream
            | 0x1000 // send TTS
            | 0x40000 // external emojis
            | 0x100000 // connect
            | 0x200000 // speak
            | 0x400000 // mute members
            | 0x800000 // deafen members
            | 0x1000000 // move members
            | 0x2000000 // use voice activity
            | 0x80000000 // use application commands
            | 0x100000000 // request to speak (conférences)
            | 0x200000000 // manage events
            | 0x400000000 // manage threads
            | 0x800000000 // create public threads
            | 0x1000000000 // create private threads
            | 0x2000000000 // external stickers
            | 0x4000000000 // send in threads
            | 0x8000000000 // activities
            | 0x40000000000 // soundboard
            | 0x200000000000 // external sounds
            | 0x400000000000 // voice messages
            | 0x2000000000000; // polls
        let mut url = format!(
            "https://discord.com/oauth2/authorize?client_id={}&scope=bot%20applications.commands&permissions={}",
            self.client_id, perms
        );
        if let Some(g) = guild_id {
            url.push_str(&format!("&guild_id={g}&disable_guild_select=true"));
        }
        url
    }
}

impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("discord_token", &"<redacted>")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("database_url", &self.database_url)
            .field("bind_addr", &self.bind_addr)
            .field("frontend_url", &self.frontend_url)
            .finish()
    }
}
