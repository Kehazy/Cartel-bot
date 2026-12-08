use anyhow::Result;

use crate::{Db, LevelRow};

impl Db {
    pub async fn get_level(&self, guild_id: i64, user_id: i64) -> Result<Option<LevelRow>> {
        Ok(sqlx::query_as("SELECT * FROM levels WHERE guild_id = ? AND user_id = ?")
            .bind(guild_id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn upsert_level(&self, row: &LevelRow) -> Result<()> {
        sqlx::query(
            "INSERT INTO levels (guild_id, user_id, xp, level, messages, last_xp_at) VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(guild_id, user_id) DO UPDATE SET xp = excluded.xp, level = excluded.level,
                messages = excluded.messages, last_xp_at = excluded.last_xp_at",
        )
        .bind(row.guild_id)
        .bind(row.user_id)
        .bind(row.xp)
        .bind(row.level)
        .bind(row.messages)
        .bind(row.last_xp_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn leaderboard(&self, guild_id: i64, limit: i64, offset: i64) -> Result<Vec<LevelRow>> {
        Ok(sqlx::query_as("SELECT * FROM levels WHERE guild_id = ? ORDER BY xp DESC LIMIT ? OFFSET ?")
            .bind(guild_id)
            .bind(limit.clamp(1, 100))
            .bind(offset.max(0))
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn rank_of(&self, guild_id: i64, xp: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) + 1 FROM levels WHERE guild_id = ? AND xp > ?")
            .bind(guild_id)
            .bind(xp)
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }

    pub async fn reset_levels(&self, guild_id: i64, user_id: Option<i64>) -> Result<u64> {
        let r = match user_id {
            Some(u) => sqlx::query("DELETE FROM levels WHERE guild_id = ? AND user_id = ?").bind(guild_id).bind(u),
            None => sqlx::query("DELETE FROM levels WHERE guild_id = ?").bind(guild_id),
        }
        .execute(&self.pool)
        .await?;
        Ok(r.rows_affected())
    }
}
