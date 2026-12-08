use anyhow::Result;
use nexus_core::now;

use crate::{Db, GuildRow};

impl Db {
    pub async fn upsert_guild(&self, guild_id: i64, name: &str, icon: Option<&str>, member_count: i64) -> Result<()> {
        sqlx::query(
            "INSERT INTO guilds (guild_id, name, icon, member_count, active, joined_at) VALUES (?, ?, ?, ?, 1, ?)
             ON CONFLICT(guild_id) DO UPDATE SET name = excluded.name, icon = excluded.icon,
                member_count = excluded.member_count, active = 1",
        )
        .bind(guild_id)
        .bind(name)
        .bind(icon)
        .bind(member_count)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn set_guild_inactive(&self, guild_id: i64) -> Result<()> {
        sqlx::query("UPDATE guilds SET active = 0 WHERE guild_id = ?").bind(guild_id).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn list_guilds(&self) -> Result<Vec<GuildRow>> {
        Ok(sqlx::query_as("SELECT * FROM guilds WHERE active = 1").fetch_all(&self.pool).await?)
    }
}
