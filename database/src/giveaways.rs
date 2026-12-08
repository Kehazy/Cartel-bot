use anyhow::Result;
use nexus_core::now;

use crate::{Db, GiveawayRow, NewGiveaway};

impl Db {
    pub async fn create_giveaway(&self, g: &NewGiveaway) -> Result<GiveawayRow> {
        Ok(sqlx::query_as(
            "INSERT INTO giveaways (guild_id, channel_id, host_id, prize, description, winners_count, required_role_id,
                min_account_age_days, min_level, seed, commitment, ends_at, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING *",
        )
        .bind(g.guild_id)
        .bind(g.channel_id)
        .bind(g.host_id)
        .bind(&g.prize)
        .bind(&g.description)
        .bind(g.winners_count)
        .bind(g.required_role_id)
        .bind(g.min_account_age_days)
        .bind(g.min_level)
        .bind(&g.seed)
        .bind(&g.commitment)
        .bind(g.ends_at)
        .bind(now())
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn set_giveaway_message(&self, id: i64, message_id: i64) -> Result<()> {
        sqlx::query("UPDATE giveaways SET message_id = ? WHERE id = ?")
            .bind(message_id)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_giveaway(&self, id: i64) -> Result<Option<GiveawayRow>> {
        Ok(sqlx::query_as("SELECT * FROM giveaways WHERE id = ?").bind(id).fetch_optional(&self.pool).await?)
    }

    pub async fn list_giveaways(&self, guild_id: i64, limit: i64) -> Result<Vec<GiveawayRow>> {
        Ok(sqlx::query_as("SELECT * FROM giveaways WHERE guild_id = ? ORDER BY id DESC LIMIT ?")
            .bind(guild_id)
            .bind(limit.clamp(1, 200))
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn due_giveaways(&self) -> Result<Vec<GiveawayRow>> {
        Ok(sqlx::query_as("SELECT * FROM giveaways WHERE status = 'running' AND ends_at <= ?")
            .bind(now())
            .fetch_all(&self.pool)
            .await?)
    }

    /// Passe un giveaway à l'état terminé. Retourne false s'il l'était déjà (évite un double tirage).
    pub async fn finish_giveaway(&self, id: i64, winners: &[u64], status: &str) -> Result<bool> {
        let json = serde_json::to_string(&winners.iter().map(|w| w.to_string()).collect::<Vec<_>>())?;
        Ok(sqlx::query("UPDATE giveaways SET status = ?, winners = ?, ends_at = MIN(ends_at, ?) WHERE id = ? AND status = 'running'")
            .bind(status)
            .bind(json)
            .bind(now())
            .bind(id)
            .execute(&self.pool)
            .await?
            .rows_affected()
            > 0)
    }

    pub async fn set_reroll(&self, id: i64, winners: &[u64]) -> Result<()> {
        let json = serde_json::to_string(&winners.iter().map(|w| w.to_string()).collect::<Vec<_>>())?;
        sqlx::query("UPDATE giveaways SET winners = ?, rerolls = rerolls + 1 WHERE id = ?")
            .bind(json)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_giveaway(&self, guild_id: i64, id: i64) -> Result<bool> {
        Ok(sqlx::query("DELETE FROM giveaways WHERE guild_id = ? AND id = ?")
            .bind(guild_id)
            .bind(id)
            .execute(&self.pool)
            .await?
            .rows_affected()
            > 0)
    }

    /// Inscrit ou désinscrit (bascule). Retourne true si l'utilisateur est désormais inscrit.
    pub async fn toggle_entry(&self, giveaway_id: i64, user_id: i64) -> Result<bool> {
        let removed = sqlx::query("DELETE FROM giveaway_entries WHERE giveaway_id = ? AND user_id = ?")
            .bind(giveaway_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?
            .rows_affected();
        if removed > 0 {
            return Ok(false);
        }
        sqlx::query("INSERT INTO giveaway_entries (giveaway_id, user_id, entered_at) VALUES (?, ?, ?)")
            .bind(giveaway_id)
            .bind(user_id)
            .bind(now())
            .execute(&self.pool)
            .await?;
        Ok(true)
    }

    /// Participants triés par identifiant croissant (ordre canonique utilisé par le tirage vérifiable).
    pub async fn giveaway_entries(&self, giveaway_id: i64) -> Result<Vec<u64>> {
        let rows: Vec<(i64,)> = sqlx::query_as("SELECT user_id FROM giveaway_entries WHERE giveaway_id = ?")
            .bind(giveaway_id)
            .fetch_all(&self.pool)
            .await?;
        let mut v: Vec<u64> = rows.into_iter().map(|(u,)| u as u64).collect();
        v.sort_unstable();
        Ok(v)
    }

    pub async fn count_entries(&self, giveaway_id: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM giveaway_entries WHERE giveaway_id = ?")
            .bind(giveaway_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }

    pub async fn count_running_giveaways(&self, guild_id: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM giveaways WHERE guild_id = ? AND status = 'running'")
            .bind(guild_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }
}
