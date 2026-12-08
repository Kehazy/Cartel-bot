use anyhow::Result;
use nexus_core::now;

use crate::{Db, SessionRow};

impl Db {
    pub async fn create_session(&self, row: &SessionRow) -> Result<()> {
        sqlx::query(
            "INSERT INTO sessions (token_hash, user_id, username, avatar, access_token, guilds, guilds_refreshed_at, expires_at, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&row.token_hash)
        .bind(row.user_id)
        .bind(&row.username)
        .bind(&row.avatar)
        .bind(&row.access_token)
        .bind(&row.guilds)
        .bind(row.guilds_refreshed_at)
        .bind(row.expires_at)
        .bind(row.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_session(&self, token_hash: &str) -> Result<Option<SessionRow>> {
        Ok(sqlx::query_as("SELECT * FROM sessions WHERE token_hash = ? AND expires_at > ?")
            .bind(token_hash)
            .bind(now())
            .fetch_optional(&self.pool)
            .await?)
    }

    pub async fn update_session_guilds(&self, token_hash: &str, guilds: &str) -> Result<()> {
        sqlx::query("UPDATE sessions SET guilds = ?, guilds_refreshed_at = ? WHERE token_hash = ?")
            .bind(guilds)
            .bind(now())
            .bind(token_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_session(&self, token_hash: &str) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?").bind(token_hash).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn prune_sessions(&self) -> Result<u64> {
        Ok(sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
            .bind(now())
            .execute(&self.pool)
            .await?
            .rows_affected())
    }
}
