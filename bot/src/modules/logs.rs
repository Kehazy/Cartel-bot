//! Journalisation : base de données + diffusion temps réel + salon Discord configuré.

use nexus_core::{now, LiveEvent, LogCategory, Sf};
use serde_json::Value;
use serenity::all::*;

use crate::util::{cid, truncate};
use crate::BotState;

pub struct LogEntry<'a> {
    pub guild: u64,
    pub category: LogCategory,
    pub kind: &'a str,
    pub message: String,
    pub user: Option<u64>,
    pub actor: Option<u64>,
    pub details: Value,
}

impl<'a> LogEntry<'a> {
    pub fn new(guild: u64, category: LogCategory, kind: &'a str, message: impl Into<String>) -> Self {
        Self { guild, category, kind, message: message.into(), user: None, actor: None, details: Value::Null }
    }
    pub fn user(mut self, u: impl Into<Option<u64>>) -> Self {
        self.user = u.into();
        self
    }
    pub fn actor(mut self, a: impl Into<Option<u64>>) -> Self {
        self.actor = a.into();
        self
    }
    pub fn details(mut self, d: Value) -> Self {
        self.details = d;
        self
    }
}

pub async fn log(state: &BotState, e: LogEntry<'_>) {
    let ts = now();
    let details = if e.details.is_null() { serde_json::json!({}) } else { e.details.clone() };
    if let Err(err) = state
        .db
        .insert_event(
            e.guild as i64,
            e.category.as_str(),
            e.kind,
            &e.message,
            e.user.map(|u| u as i64),
            e.actor.map(|a| a as i64),
            &details,
            ts,
        )
        .await
    {
        tracing::error!("écriture journal : {err:#}");
    }
    state.bus.publish(LiveEvent {
        guild_id: Sf(e.guild),
        category: e.category,
        kind: e.kind.to_string(),
        message: e.message.clone(),
        user_id: e.user.map(Sf),
        actor_id: e.actor.map(Sf),
        details: details.clone(),
        created_at: ts,
    });

    let cfg = state.config(e.guild).await;
    let Some(channel) = cfg.logs.channel_for(e.category) else { return };
    if channel.0 == 0 {
        return;
    }
    let mut embed = CreateEmbed::new()
        .color(e.category.color())
        .title(format!("{} · {}", category_label(e.category), e.kind))
        .description(truncate(&e.message, 4000))
        .timestamp(Timestamp::now());
    if let Some(u) = e.user {
        embed = embed.field("Utilisateur", format!("<@{u}> (`{u}`)"), true);
    }
    if let Some(a) = e.actor {
        embed = embed.field("Auteur", format!("<@{a}> (`{a}`)"), true);
    }
    if let Value::Object(map) = &details {
        for (k, v) in map.iter().take(8) {
            let val = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if !val.is_empty() && val != "null" {
                embed = embed.field(k, truncate(&val, 1000), true);
            }
        }
    }
    let msg = CreateMessage::new().embed(embed).allowed_mentions(CreateAllowedMentions::new());
    // Envoi en arrière-plan : les sanctions et réponses n'attendent jamais Discord pour le journal.
    let http = state.d().http.clone();
    let guild = e.guild;
    tokio::spawn(async move {
        if let Err(err) = cid(channel.0).send_message(&*http, msg).await {
            tracing::warn!(guild, "envoi du journal impossible : {err}");
        }
    });
}

/// Journalise une erreur du bot (catégorie « errors »).
pub async fn error(state: &BotState, guild: u64, context: &str, err: impl std::fmt::Display) {
    tracing::warn!(guild, "{context} : {err}");
    log(state, LogEntry::new(guild, LogCategory::Errors, "error", format!("{context} : {err}"))).await;
}

pub fn category_label(c: LogCategory) -> &'static str {
    match c {
        LogCategory::Moderation => "🔨 Modération",
        LogCategory::Security => "🛡️ Sécurité",
        LogCategory::Antiraid => "🚨 Anti-raid",
        LogCategory::Members => "👥 Membres",
        LogCategory::Boosts => "💜 Boosts",
        LogCategory::Giveaways => "🎉 Giveaways",
        LogCategory::Server => "⚙️ Serveur",
        LogCategory::Automations => "🤖 Automatisations",
        LogCategory::Errors => "❌ Erreurs",
    }
}
