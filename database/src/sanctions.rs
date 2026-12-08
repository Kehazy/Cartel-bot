use anyhow::Result;
use nexus_core::now;
use sqlx::QueryBuilder;

use crate::{Db, SanctionRow};

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub async fn add_sanction(
        &self,
        guild_id: i64,
        user_id: i64,
        moderator_id: i64,
        kind: &str,
        reason: &str,
        duration_secs: Option<i64>,
        source: &str,
    ) -> Result<SanctionRow> {
        Ok(sqlx::query_as(
            "INSERT INTO sanctions (guild_id, user_id, moderator_id, kind, reason, duration_secs, source, active, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?) RETURNING *",
        )
        .bind(guild_id)
        .bind(user_id)
        .bind(moderator_id)
        .bind(kind)
        .bind(reason)
        .bind(duration_secs)
        .bind(source)
        .bind(now())
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn get_sanction(&self, guild_id: i64, id: i64) -> Result<Option<SanctionRow>> {
        Ok(sqlx::query_as("SELECT * FROM sanctions WHERE guild_id = ? AND id = ?")
            .bind(guild_id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn set_sanction_active(&self, guild_id: i64, id: i64, active: bool) -> Result<bool> {
        Ok(sqlx::query("UPDATE sanctions SET active = ? WHERE guild_id = ? AND id = ?")
            .bind(active)
            .bind(guild_id)
            .bind(id)
            .execute(&self.pool)
            .await?
            .rows_affected()
            > 0)
    }

    /// Désactive les sanctions actives d'un type donné (ex. lever un ban/timeout).
    pub async fn deactivate_sanctions(&self, guild_id: i64, user_id: i64, kind: &str) -> Result<()> {
        sqlx::query("UPDATE sanctions SET active = 0 WHERE guild_id = ? AND user_id = ? AND kind = ? AND active = 1")
            .bind(guild_id)
            .bind(user_id)
            .bind(kind)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Nombre d'avertissements actifs (non expirés).
    pub async fn active_warn_count(&self, guild_id: i64, user_id: i64, expiry_days: u32) -> Result<i64> {
        let since = if expiry_days == 0 { 0 } else { now() - expiry_days as i64 * 86_400 };
        let (n,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM sanctions WHERE guild_id = ? AND user_id = ? AND kind = 'warn' AND active = 1 AND created_at >= ?",
        )
        .bind(guild_id)
        .bind(user_id)
        .bind(since)
        .fetch_one(&self.pool)
        .await?;
        Ok(n)
    }

    pub async fn list_sanctions(
        &self,
        guild_id: i64,
        user_id: Option<i64>,
        kind: Option<&str>,
        before_id: Option<i64>,
        limit: i64,
    ) -> Result<Vec<SanctionRow>> {
        let mut q = QueryBuilder::new("SELECT * FROM sanctions WHERE guild_id = ");
        q.push_bind(guild_id);
        if let Some(u) = user_id {
            q.push(" AND user_id = ").push_bind(u);
        }
        if let Some(k) = kind {
            q.push(" AND kind = ").push_bind(k.to_string());
        }
        if let Some(b) = before_id {
            q.push(" AND id < ").push_bind(b);
        }
        q.push(" ORDER BY id DESC LIMIT ").push_bind(limit.clamp(1, 200));
        Ok(q.build_query_as().fetch_all(&self.pool).await?)
    }

    pub async fn count_sanctions_since(&self, guild_id: i64, since: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sanctions WHERE guild_id = ? AND created_at >= ?")
            .bind(guild_id)
            .bind(since)
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }
}
