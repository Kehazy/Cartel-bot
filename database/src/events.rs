use anyhow::Result;
use sqlx::QueryBuilder;

use crate::{Db, EventFilter, EventRow};

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_event(
        &self,
        guild_id: i64,
        category: &str,
        kind: &str,
        message: &str,
        user_id: Option<i64>,
        actor_id: Option<i64>,
        details: &serde_json::Value,
        created_at: i64,
    ) -> Result<i64> {
        let id = sqlx::query(
            "INSERT INTO events (guild_id, category, kind, message, user_id, actor_id, details, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(guild_id)
        .bind(category)
        .bind(kind)
        .bind(message)
        .bind(user_id)
        .bind(actor_id)
        .bind(details.to_string())
        .bind(created_at)
        .execute(&self.pool)
        .await?
        .last_insert_rowid();
        Ok(id)
    }

    pub async fn list_events(&self, guild_id: i64, f: &EventFilter) -> Result<Vec<EventRow>> {
        let mut q = QueryBuilder::new("SELECT * FROM events WHERE guild_id = ");
        q.push_bind(guild_id);
        if let Some(c) = &f.category {
            q.push(" AND category = ").push_bind(c.clone());
        }
        if let Some(k) = &f.kind {
            q.push(" AND kind = ").push_bind(k.clone());
        }
        if let Some(u) = f.user_id {
            q.push(" AND (user_id = ").push_bind(u).push(" OR actor_id = ").push_bind(u).push(")");
        }
        if let Some(s) = &f.search {
            q.push(" AND message LIKE ").push_bind(format!("%{}%", s.replace(['%', '_'], "")));
        }
        if let Some(b) = f.before_id {
            q.push(" AND id < ").push_bind(b);
        }
        q.push(" ORDER BY id DESC LIMIT ").push_bind(f.limit.clamp(1, 200));
        Ok(q.build_query_as().fetch_all(&self.pool).await?)
    }

    pub async fn count_events_since(&self, guild_id: i64, category: &str, since: i64) -> Result<i64> {
        let (n,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM events WHERE guild_id = ? AND category = ? AND created_at >= ?")
                .bind(guild_id)
                .bind(category)
                .bind(since)
                .fetch_one(&self.pool)
                .await?;
        Ok(n)
    }

    /// Purge des journaux plus anciens que `before` (rétention).
    pub async fn prune_events(&self, before: i64) -> Result<u64> {
        Ok(sqlx::query("DELETE FROM events WHERE created_at < ?")
            .bind(before)
            .execute(&self.pool)
            .await?
            .rows_affected())
    }
}
