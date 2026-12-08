//! Couche d'accès aux données (SQLite via sqlx). Toutes les requêtes sont paramétrées :
//! aucune concaténation de valeurs utilisateur dans le SQL.

mod automations;
mod config;
mod events;
mod giveaways;
mod guilds;
mod levels;
pub mod models;
mod sanctions;
mod security;
mod sessions;
mod stats;
mod suggestions;
mod tickets;

use anyhow::{Context, Result};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use std::str::FromStr;
use std::time::Duration;

pub use models::*;
pub use stats::StatField;

#[derive(Clone)]
pub struct Db {
    pub pool: SqlitePool,
}

impl Db {
    pub async fn connect(url: &str) -> Result<Self> {
        if let Some(path) = url.strip_prefix("sqlite://").or_else(|| url.strip_prefix("sqlite:")) {
            let path = path.split('?').next().unwrap_or(path);
            if path != ":memory:" {
                if let Some(parent) = std::path::Path::new(path).parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent).ok();
                    }
                }
            }
        }
        let opts = SqliteConnectOptions::from_str(url)
            .context("DATABASE_URL invalide")?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(10));
        let max = if url.contains(":memory:") { 1 } else { 8 };
        let pool = SqlitePoolOptions::new().max_connections(max).connect_with(opts).await?;
        let db = Self { pool };
        db.migrate().await?;
        Ok(db)
    }

    pub async fn migrate(&self) -> Result<()> {
        sqlx::migrate!("../migrations").run(&self.pool).await.context("migration de la base")?;
        Ok(())
    }
}
