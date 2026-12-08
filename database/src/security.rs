use anyhow::Result;
use nexus_core::now;

use crate::{Db, HoneypotHitRow, LockdownRow, QuarantineRow};

impl Db {
    // ------------------------------------------------------------ honeypot

    #[allow(clippy::too_many_arguments)]
    pub async fn add_honeypot_hit(
        &self,
        guild_id: i64,
        user_id: i64,
        channel_id: i64,
        kind: &str,
        content: &str,
        score: i64,
        signals: &[String],
        action_taken: &str,
    ) -> Result<HoneypotHitRow> {
        Ok(sqlx::query_as(
            "INSERT INTO honeypot_hits (guild_id, user_id, channel_id, kind, content, score, signals, action_taken, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING *",
        )
        .bind(guild_id)
        .bind(user_id)
        .bind(channel_id)
        .bind(kind)
        .bind(content)
        .bind(score)
        .bind(serde_json::to_string(signals)?)
        .bind(action_taken)
        .bind(now())
        .fetch_one(&self.pool)
        .await?)
    }

    /// Score cumulé d'un utilisateur sur une fenêtre glissante.
    pub async fn honeypot_score(&self, guild_id: i64, user_id: i64, since: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as(
            "SELECT COALESCE(SUM(score), 0) FROM honeypot_hits WHERE guild_id = ? AND user_id = ? AND created_at >= ?",
        )
        .bind(guild_id)
        .bind(user_id)
        .bind(since)
        .fetch_one(&self.pool)
        .await?;
        Ok(n)
    }

    pub async fn list_honeypot_hits(&self, guild_id: i64, limit: i64) -> Result<Vec<HoneypotHitRow>> {
        Ok(sqlx::query_as("SELECT * FROM honeypot_hits WHERE guild_id = ? ORDER BY id DESC LIMIT ?")
            .bind(guild_id)
            .bind(limit.clamp(1, 200))
            .fetch_all(&self.pool)
            .await?)
    }

    // ------------------------------------------------------------ quarantaine

    pub async fn add_quarantine(&self, guild_id: i64, user_id: i64, previous_roles: &[u64], reason: &str) -> Result<()> {
        let roles = serde_json::to_string(&previous_roles.iter().map(|r| r.to_string()).collect::<Vec<_>>())?;
        sqlx::query(
            "INSERT INTO quarantines (guild_id, user_id, previous_roles, reason, created_at) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(guild_id, user_id) DO UPDATE SET reason = excluded.reason",
        )
        .bind(guild_id)
        .bind(user_id)
        .bind(roles)
        .bind(reason)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_quarantine(&self, guild_id: i64, user_id: i64) -> Result<Option<QuarantineRow>> {
        Ok(sqlx::query_as("SELECT * FROM quarantines WHERE guild_id = ? AND user_id = ?")
            .bind(guild_id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn remove_quarantine(&self, guild_id: i64, user_id: i64) -> Result<()> {
        sqlx::query("DELETE FROM quarantines WHERE guild_id = ? AND user_id = ?")
            .bind(guild_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn list_quarantines(&self, guild_id: i64) -> Result<Vec<QuarantineRow>> {
        Ok(sqlx::query_as("SELECT * FROM quarantines WHERE guild_id = ? ORDER BY created_at DESC")
            .bind(guild_id)
            .fetch_all(&self.pool)
            .await?)
    }

    // ------------------------------------------------------------ lockdown

    pub async fn get_lockdown(&self, guild_id: i64) -> Result<Option<LockdownRow>> {
        Ok(sqlx::query_as("SELECT * FROM lockdowns WHERE guild_id = ?")
            .bind(guild_id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn set_lockdown(&self, row: &LockdownRow) -> Result<()> {
        sqlx::query(
            "INSERT INTO lockdowns (guild_id, reason, started_at, ends_at, previous_verification, locked_channels)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(guild_id) DO UPDATE SET reason = excluded.reason, ends_at = excluded.ends_at",
        )
        .bind(row.guild_id)
        .bind(&row.reason)
        .bind(row.started_at)
        .bind(row.ends_at)
        .bind(row.previous_verification)
        .bind(&row.locked_channels)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn clear_lockdown(&self, guild_id: i64) -> Result<Option<LockdownRow>> {
        Ok(sqlx::query_as("DELETE FROM lockdowns WHERE guild_id = ? RETURNING *")
            .bind(guild_id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn expired_lockdowns(&self) -> Result<Vec<LockdownRow>> {
        Ok(sqlx::query_as("SELECT * FROM lockdowns WHERE ends_at IS NOT NULL AND ends_at <= ?")
            .bind(now())
            .fetch_all(&self.pool)
            .await?)
    }
}
