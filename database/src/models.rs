use nexus_core::snowflake::{ser_id, ser_opt_id};
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct EventRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    pub category: String,
    pub kind: String,
    pub message: String,
    #[serde(serialize_with = "ser_opt_id")]
    pub user_id: Option<i64>,
    #[serde(serialize_with = "ser_opt_id")]
    pub actor_id: Option<i64>,
    pub details: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct SanctionRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub user_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub moderator_id: i64,
    pub kind: String,
    pub reason: String,
    pub duration_secs: Option<i64>,
    pub source: String,
    pub active: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct GiveawayRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub channel_id: i64,
    #[serde(serialize_with = "ser_opt_id")]
    pub message_id: Option<i64>,
    #[serde(serialize_with = "ser_id")]
    pub host_id: i64,
    pub prize: String,
    pub description: String,
    pub winners_count: i64,
    #[serde(serialize_with = "ser_opt_id")]
    pub required_role_id: Option<i64>,
    pub min_account_age_days: i64,
    pub min_level: i64,
    /// La graine n'est révélée qu'une fois le giveaway terminé (voir `public_seed`).
    #[serde(skip)]
    pub seed: String,
    pub commitment: String,
    pub winners: String,
    pub status: String,
    pub rerolls: i64,
    pub ends_at: i64,
    pub created_at: i64,
}

impl GiveawayRow {
    pub fn winner_ids(&self) -> Vec<u64> {
        serde_json::from_str::<Vec<String>>(&self.winners)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|s| s.parse().ok())
            .collect()
    }
    pub fn public_seed(&self) -> Option<&str> {
        (self.status != "running").then_some(self.seed.as_str())
    }
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct TicketRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    pub number: i64,
    #[serde(serialize_with = "ser_id")]
    pub channel_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub user_id: i64,
    pub status: String,
    #[serde(serialize_with = "ser_opt_id")]
    pub claimed_by: Option<i64>,
    pub transcript: Option<String>,
    pub created_at: i64,
    pub closed_at: Option<i64>,
    #[serde(serialize_with = "ser_opt_id")]
    pub closed_by: Option<i64>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct SuggestionRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub channel_id: i64,
    #[serde(serialize_with = "ser_opt_id")]
    pub message_id: Option<i64>,
    #[serde(serialize_with = "ser_id")]
    pub user_id: i64,
    pub content: String,
    pub status: String,
    pub upvotes: i64,
    pub downvotes: i64,
    #[serde(serialize_with = "ser_opt_id")]
    pub reviewed_by: Option<i64>,
    pub review_note: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct LevelRow {
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub user_id: i64,
    pub xp: i64,
    pub level: i64,
    pub messages: i64,
    pub last_xp_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AutoresponderRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    pub trigger: String,
    pub match_type: String,
    pub response: String,
    pub reply: bool,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ScheduledRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub channel_id: i64,
    pub content: String,
    pub embed_title: String,
    pub embed_description: String,
    pub embed_color: String,
    pub next_run: i64,
    pub interval_minutes: i64,
    pub enabled: bool,
    pub last_run: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow, Default)]
pub struct StatsRow {
    pub day: String,
    pub joins: i64,
    pub leaves: i64,
    pub messages: i64,
    pub boosts: i64,
    pub mod_actions: i64,
    pub security_events: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct HoneypotHitRow {
    pub id: i64,
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub user_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub channel_id: i64,
    pub kind: String,
    pub content: String,
    pub score: i64,
    pub signals: String,
    pub action_taken: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct QuarantineRow {
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    #[serde(serialize_with = "ser_id")]
    pub user_id: i64,
    pub previous_roles: String,
    pub reason: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct LockdownRow {
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    pub reason: String,
    pub started_at: i64,
    pub ends_at: Option<i64>,
    pub previous_verification: Option<i64>,
    pub locked_channels: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct SessionRow {
    pub token_hash: String,
    pub user_id: i64,
    pub username: String,
    pub avatar: Option<String>,
    pub access_token: String,
    pub guilds: String,
    pub guilds_refreshed_at: i64,
    pub expires_at: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct GuildRow {
    #[serde(serialize_with = "ser_id")]
    pub guild_id: i64,
    pub name: String,
    pub icon: Option<String>,
    pub member_count: i64,
    pub active: bool,
    pub joined_at: i64,
}

/// Paramètres de création d'un giveaway.
#[derive(Debug, Clone)]
pub struct NewGiveaway {
    pub guild_id: i64,
    pub channel_id: i64,
    pub host_id: i64,
    pub prize: String,
    pub description: String,
    pub winners_count: i64,
    pub required_role_id: Option<i64>,
    pub min_account_age_days: i64,
    pub min_level: i64,
    pub seed: String,
    pub commitment: String,
    pub ends_at: i64,
}

/// Filtre de recherche des journaux.
#[derive(Debug, Clone, Default)]
pub struct EventFilter {
    pub category: Option<String>,
    pub kind: Option<String>,
    pub user_id: Option<i64>,
    pub search: Option<String>,
    pub before_id: Option<i64>,
    pub limit: i64,
}
