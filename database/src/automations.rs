use anyhow::Result;
use nexus_core::now;

use crate::{AutoresponderRow, Db, ScheduledRow};

impl Db {
    // ------------------------------------------------------------ autoresponders

    pub async fn list_autoresponders(&self, guild_id: i64) -> Result<Vec<AutoresponderRow>> {
        Ok(sqlx::query_as("SELECT * FROM autoresponders WHERE guild_id = ? ORDER BY id")
            .bind(guild_id)
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn create_autoresponder(
        &self,
        guild_id: i64,
        trigger: &str,
        match_type: &str,
        response: &str,
        reply: bool,
        enabled: bool,
    ) -> Result<AutoresponderRow> {
        Ok(sqlx::query_as(
            "INSERT INTO autoresponders (guild_id, trigger, match_type, response, reply, enabled, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING *",
        )
        .bind(guild_id)
        .bind(trigger)
        .bind(match_type)
        .bind(response)
        .bind(reply)
        .bind(enabled)
        .bind(now())
        .fetch_one(&self.pool)
        .await?)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_autoresponder(
        &self,
        guild_id: i64,
        id: i64,
        trigger: &str,
        match_type: &str,
        response: &str,
        reply: bool,
        enabled: bool,
    ) -> Result<Option<AutoresponderRow>> {
        Ok(sqlx::query_as(
            "UPDATE autoresponders SET trigger = ?, match_type = ?, response = ?, reply = ?, enabled = ?
             WHERE guild_id = ? AND id = ? RETURNING *",
        )
        .bind(trigger)
        .bind(match_type)
        .bind(response)
        .bind(reply)
        .bind(enabled)
        .bind(guild_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn delete_autoresponder(&self, guild_id: i64, id: i64) -> Result<bool> {
        Ok(sqlx::query("DELETE FROM autoresponders WHERE guild_id = ? AND id = ?")
            .bind(guild_id)
            .bind(id)
            .execute(&self.pool)
            .await?
            .rows_affected()
            > 0)
    }

    // ------------------------------------------------------------ messages programmés

    pub async fn list_scheduled(&self, guild_id: i64) -> Result<Vec<ScheduledRow>> {
        Ok(sqlx::query_as("SELECT * FROM scheduled_messages WHERE guild_id = ? ORDER BY next_run")
            .bind(guild_id)
            .fetch_all(&self.pool)
            .await?)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_scheduled(
        &self,
        id: Option<i64>,
        guild_id: i64,
        channel_id: i64,
        content: &str,
        embed_title: &str,
        embed_description: &str,
        embed_color: &str,
        next_run: i64,
        interval_minutes: i64,
        enabled: bool,
    ) -> Result<Option<ScheduledRow>> {
        let q = match id {
            Some(id) => sqlx::query_as(
                "UPDATE scheduled_messages SET channel_id = ?, content = ?, embed_title = ?, embed_description = ?,
                    embed_color = ?, next_run = ?, interval_minutes = ?, enabled = ? WHERE guild_id = ? AND id = ? RETURNING *",
            )
            .bind(channel_id)
            .bind(content)
            .bind(embed_title)
            .bind(embed_description)
            .bind(embed_color)
            .bind(next_run)
            .bind(interval_minutes)
            .bind(enabled)
            .bind(guild_id)
            .bind(id),
            None => sqlx::query_as(
                "INSERT INTO scheduled_messages (channel_id, content, embed_title, embed_description, embed_color, next_run,
                    interval_minutes, enabled, guild_id, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING *",
            )
            .bind(channel_id)
            .bind(content)
            .bind(embed_title)
            .bind(embed_description)
            .bind(embed_color)
            .bind(next_run)
            .bind(interval_minutes)
            .bind(enabled)
            .bind(guild_id)
            .bind(now()),
        };
        Ok(q.fetch_optional(&self.pool).await?)
    }

    pub async fn delete_scheduled(&self, guild_id: i64, id: i64) -> Result<bool> {
        Ok(sqlx::query("DELETE FROM scheduled_messages WHERE guild_id = ? AND id = ?")
            .bind(guild_id)
            .bind(id)
            .execute(&self.pool)
            .await?
            .rows_affected()
            > 0)
    }

    pub async fn due_scheduled(&self) -> Result<Vec<ScheduledRow>> {
        Ok(sqlx::query_as("SELECT * FROM scheduled_messages WHERE enabled = 1 AND next_run <= ? LIMIT 50")
            .bind(now())
            .fetch_all(&self.pool)
            .await?)
    }

    /// Après exécution : reprogramme (récurrent) ou désactive (ponctuel).
    pub async fn mark_scheduled_run(&self, row: &ScheduledRow) -> Result<()> {
        let t = now();
        if row.interval_minutes > 0 {
            let step = row.interval_minutes * 60;
            let mut next = row.next_run + step;
            if next <= t {
                next = t + step;
            }
            sqlx::query("UPDATE scheduled_messages SET next_run = ?, last_run = ? WHERE id = ?")
                .bind(next)
                .bind(t)
                .bind(row.id)
                .execute(&self.pool)
                .await?;
        } else {
            sqlx::query("UPDATE scheduled_messages SET enabled = 0, last_run = ? WHERE id = ?")
                .bind(t)
                .bind(row.id)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }
}
