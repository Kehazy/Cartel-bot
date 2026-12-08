use anyhow::Result;
use nexus_core::{now, GuildConfig};

use crate::Db;

impl Db {
    pub async fn get_config(&self, guild_id: i64) -> Result<GuildConfig> {
        let row: Option<(String,)> = sqlx::query_as("SELECT config FROM guild_configs WHERE guild_id = ?")
            .bind(guild_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(match row {
            Some((json,)) => serde_json::from_str(&json).unwrap_or_else(|e| {
                tracing::error!(guild_id, "configuration corrompue, valeurs par défaut utilisées : {e}");
                GuildConfig::default()
            }),
            None => GuildConfig::default(),
        })
    }

    pub async fn save_config(&self, guild_id: i64, cfg: &GuildConfig, by: Option<i64>) -> Result<()> {
        let json = serde_json::to_string(cfg)?;
        sqlx::query(
            "INSERT INTO guild_configs (guild_id, config, updated_at, updated_by) VALUES (?, ?, ?, ?)
             ON CONFLICT(guild_id) DO UPDATE SET config = excluded.config, updated_at = excluded.updated_at, updated_by = excluded.updated_by",
        )
        .bind(guild_id)
        .bind(json)
        .bind(now())
        .bind(by)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
