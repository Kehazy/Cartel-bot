//! Réponses automatiques (déclencheurs) et réactions automatiques.

use dashmap::DashMap;
use nexus_core::GuildConfig;
use nexus_db::AutoresponderRow;
use regex::{Regex, RegexBuilder};
use serenity::all::*;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crate::template::render;
use crate::util::{safe_mentions, vars_for};
use crate::BotState;

/// Cache des réponses automatiques par serveur (invalidé à chaque modification depuis le dashboard).
static CACHE: LazyLock<DashMap<u64, (Instant, Vec<AutoresponderRow>)>> = LazyLock::new(DashMap::new);
static REGEX_CACHE: LazyLock<DashMap<String, Option<Regex>>> = LazyLock::new(DashMap::new);
/// Anti-boucle : une réponse par salon toutes les 3 secondes maximum.
static COOLDOWN: LazyLock<DashMap<(u64, i64), Instant>> = LazyLock::new(DashMap::new);

pub fn invalidate(guild: u64) {
    CACHE.remove(&guild);
}

pub const MATCH_TYPES: &[&str] = &["exact", "contains", "starts_with", "regex"];

fn compile(pattern: &str) -> Option<Regex> {
    REGEX_CACHE
        .entry(pattern.to_string())
        .or_insert_with(|| RegexBuilder::new(pattern).case_insensitive(true).size_limit(1 << 16).build().ok())
        .clone()
}

/// Valide un motif regex (taille limitée pour éviter les abus).
pub fn validate_pattern(match_type: &str, trigger: &str) -> Result<(), String> {
    if !MATCH_TYPES.contains(&match_type) {
        return Err("Type de correspondance invalide.".into());
    }
    if match_type == "regex" && RegexBuilder::new(trigger).size_limit(1 << 16).build().is_err() {
        return Err("Expression régulière invalide ou trop complexe.".into());
    }
    Ok(())
}

pub fn matches(row: &AutoresponderRow, content: &str) -> bool {
    let c = content.trim().to_lowercase();
    let t = row.trigger.trim().to_lowercase();
    match row.match_type.as_str() {
        "exact" => c == t,
        "starts_with" => c.starts_with(&t),
        "regex" => compile(&row.trigger).map(|r| r.is_match(content)).unwrap_or(false),
        _ => c.contains(&t),
    }
}

pub async fn on_message(state: &BotState, msg: &Message, cfg: &GuildConfig) {
    let Some(guild) = msg.guild_id else { return };
    let g = guild.get();
    let d = state.d();

    // Réactions automatiques.
    for rule in &cfg.auto_reactions {
        let channel_ok = rule.channel.map(|c| c.0 == msg.channel_id.get()).unwrap_or(true);
        let trigger_ok = rule.trigger.trim().is_empty() || msg.content.to_lowercase().contains(&rule.trigger.trim().to_lowercase());
        if channel_ok && trigger_ok {
            for e in rule.emojis.iter().take(10) {
                if let Ok(reaction) = ReactionType::try_from(e.trim()) {
                    let _ = msg.react(d, reaction).await;
                }
            }
        }
    }

    // Réponses automatiques.
    let rows = {
        let cached = CACHE.get(&g).filter(|e| e.0.elapsed() < Duration::from_secs(300)).map(|e| e.1.clone());
        match cached {
            Some(r) => r,
            None => {
                let r = state.db.list_autoresponders(g as i64).await.unwrap_or_default();
                CACHE.insert(g, (Instant::now(), r.clone()));
                r
            }
        }
    };
    for row in rows.iter().filter(|r| r.enabled) {
        if !matches(row, &msg.content) {
            continue;
        }
        let key = (msg.channel_id.get(), row.id);
        if COOLDOWN.get(&key).map(|t| t.elapsed() < Duration::from_secs(3)).unwrap_or(false) {
            return;
        }
        COOLDOWN.insert(key, Instant::now());
        let text = render(&row.response, &vars_for(d, guild, &msg.author));
        let mut out = CreateMessage::new().content(crate::util::truncate(&text, 2000)).allowed_mentions(safe_mentions());
        if row.reply {
            out = out.reference_message(msg);
        }
        let _ = msg.channel_id.send_message(d, out).await;
        return;
    }
}
