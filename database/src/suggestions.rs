use anyhow::Result;
use nexus_core::now;

use crate::{Db, SuggestionRow};

impl Db {
    pub async fn create_suggestion(&self, guild_id: i64, channel_id: i64, user_id: i64, content: &str) -> Result<SuggestionRow> {
        Ok(sqlx::query_as(
            "INSERT INTO suggestions (guild_id, channel_id, user_id, content, created_at) VALUES (?, ?, ?, ?, ?) RETURNING *",
        )
        .bind(guild_id)
        .bind(channel_id)
        .bind(user_id)
        .bind(content)
        .bind(now())
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn set_suggestion_message(&self, id: i64, message_id: i64) -> Result<()> {
        sqlx::query("UPDATE suggestions SET message_id = ? WHERE id = ?")
            .bind(message_id)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_suggestion(&self, id: i64) -> Result<Option<SuggestionRow>> {
        Ok(sqlx::query_as("SELECT * FROM suggestions WHERE id = ?").bind(id).fetch_optional(&self.pool).await?)
    }

    pub async fn list_suggestions(&self, guild_id: i64, limit: i64) -> Result<Vec<SuggestionRow>> {
        Ok(sqlx::query_as("SELECT * FROM suggestions WHERE guild_id = ? ORDER BY id DESC LIMIT ?")
            .bind(guild_id)
            .bind(limit.clamp(1, 200))
            .fetch_all(&self.pool)
            .await?)
    }

    /// Enregistre un vote (+1 / -1). Revoter la même valeur retire le vote. Retourne la ligne mise à jour.
    pub async fn vote_suggestion(&self, id: i64, user_id: i64, vote: i64) -> Result<SuggestionRow> {
        let mut tx = self.pool.begin().await?;
        let existing: Option<(i64,)> = sqlx::query_as("SELECT vote FROM suggestion_votes WHERE suggestion_id = ? AND user_id = ?")
            .bind(id)
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
        match existing {
            Some((v,)) if v == vote => {
                sqlx::query("DELETE FROM suggestion_votes WHERE suggestion_id = ? AND user_id = ?")
                    .bind(id)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
            }
            _ => {
                sqlx::query(
                    "INSERT INTO suggestion_votes (suggestion_id, user_id, vote) VALUES (?, ?, ?)
                     ON CONFLICT(suggestion_id, user_id) DO UPDATE SET vote = excluded.vote",
                )
                .bind(id)
                .bind(user_id)
                .bind(vote)
                .execute(&mut *tx)
                .await?;
            }
        }
        let row: SuggestionRow = sqlx::query_as(
            "UPDATE suggestions SET
                upvotes = (SELECT COUNT(*) FROM suggestion_votes WHERE suggestion_id = ? AND vote = 1),
                downvotes = (SELECT COUNT(*) FROM suggestion_votes WHERE suggestion_id = ? AND vote = -1)
             WHERE id = ? RETURNING *",
        )
        .bind(id)
        .bind(id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(row)
    }

    pub async fn review_suggestion(&self, guild_id: i64, id: i64, status: &str, by: i64, note: &str) -> Result<Option<SuggestionRow>> {
        Ok(sqlx::query_as(
            "UPDATE suggestions SET status = ?, reviewed_by = ?, review_note = ? WHERE guild_id = ? AND id = ? RETURNING *",
        )
        .bind(status)
        .bind(by)
        .bind(note)
        .bind(guild_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }
}
