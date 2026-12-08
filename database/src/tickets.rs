use anyhow::Result;
use nexus_core::now;

use crate::{Db, TicketRow};

impl Db {
    pub async fn next_ticket_number(&self, guild_id: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COALESCE(MAX(number), 0) + 1 FROM tickets WHERE guild_id = ?")
            .bind(guild_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }

    pub async fn create_ticket(&self, guild_id: i64, number: i64, channel_id: i64, user_id: i64) -> Result<TicketRow> {
        Ok(sqlx::query_as(
            "INSERT INTO tickets (guild_id, number, channel_id, user_id, status, created_at) VALUES (?, ?, ?, ?, 'open', ?) RETURNING *",
        )
        .bind(guild_id)
        .bind(number)
        .bind(channel_id)
        .bind(user_id)
        .bind(now())
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn get_ticket(&self, guild_id: i64, id: i64) -> Result<Option<TicketRow>> {
        Ok(sqlx::query_as("SELECT * FROM tickets WHERE guild_id = ? AND id = ?")
            .bind(guild_id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn ticket_by_channel(&self, channel_id: i64) -> Result<Option<TicketRow>> {
        Ok(sqlx::query_as("SELECT * FROM tickets WHERE channel_id = ? AND status = 'open'")
            .bind(channel_id)
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn open_tickets_for(&self, guild_id: i64, user_id: i64) -> Result<i64> {
        let (n,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM tickets WHERE guild_id = ? AND user_id = ? AND status = 'open'")
                .bind(guild_id)
                .bind(user_id)
                .fetch_one(&self.pool)
                .await?;
        Ok(n)
    }

    pub async fn list_tickets(&self, guild_id: i64, status: Option<&str>, limit: i64) -> Result<Vec<TicketRow>> {
        let sql = if status.is_some() {
            "SELECT * FROM tickets WHERE guild_id = ? AND status = ? ORDER BY id DESC LIMIT ?"
        } else {
            "SELECT * FROM tickets WHERE guild_id = ? AND ? IS NULL ORDER BY id DESC LIMIT ?"
        };
        Ok(sqlx::query_as(sql)
            .bind(guild_id)
            .bind(status)
            .bind(limit.clamp(1, 200))
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn claim_ticket(&self, id: i64, by: i64) -> Result<()> {
        sqlx::query("UPDATE tickets SET claimed_by = ? WHERE id = ?").bind(by).bind(id).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn close_ticket(&self, id: i64, by: i64, transcript: &str) -> Result<bool> {
        Ok(sqlx::query(
            "UPDATE tickets SET status = 'closed', closed_at = ?, closed_by = ?, transcript = ? WHERE id = ? AND status = 'open'",
        )
        .bind(now())
        .bind(by)
        .bind(transcript)
        .bind(id)
        .execute(&self.pool)
        .await?
        .rows_affected()
            > 0)
    }

    pub async fn count_open_tickets(&self, guild_id: i64) -> Result<i64> {
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tickets WHERE guild_id = ? AND status = 'open'")
            .bind(guild_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }
}
