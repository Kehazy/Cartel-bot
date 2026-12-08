use anyhow::Result;

use crate::{Db, StatsRow};

/// Colonnes autorisées pour l'incrément (liste blanche : jamais de nom de colonne venant de l'extérieur).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatField {
    Joins,
    Leaves,
    Messages,
    Boosts,
    ModActions,
    SecurityEvents,
}

impl StatField {
    fn column(self) -> &'static str {
        match self {
            StatField::Joins => "joins",
            StatField::Leaves => "leaves",
            StatField::Messages => "messages",
            StatField::Boosts => "boosts",
            StatField::ModActions => "mod_actions",
            StatField::SecurityEvents => "security_events",
        }
    }
}

impl Db {
    pub async fn incr_stat(&self, guild_id: i64, day: &str, field: StatField, by: i64) -> Result<()> {
        let col = field.column();
        let sql = format!(
            "INSERT INTO stats_daily (guild_id, day, {col}) VALUES (?, ?, ?)
             ON CONFLICT(guild_id, day) DO UPDATE SET {col} = {col} + excluded.{col}"
        );
        sqlx::query(&sql).bind(guild_id).bind(day).bind(by).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn stats_since(&self, guild_id: i64, since_day: &str) -> Result<Vec<StatsRow>> {
        Ok(sqlx::query_as(
            "SELECT day, joins, leaves, messages, boosts, mod_actions, security_events FROM stats_daily
             WHERE guild_id = ? AND day >= ? ORDER BY day",
        )
        .bind(guild_id)
        .bind(since_day)
        .fetch_all(&self.pool)
        .await?)
    }
}


