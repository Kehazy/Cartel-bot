//! Mode lockdown : relève le niveau de vérification et verrouille les salons configurés.
//! Tout est restauré à la levée (manuelle, automatique à expiration, ou depuis le dashboard).

use nexus_core::{now, LogCategory};
use nexus_db::LockdownRow;
use serde_json::json;
use serenity::all::*;

use super::logs::{log, LogEntry};
use crate::BotState;

fn verification_to_i64(v: VerificationLevel) -> i64 {
    u8::from(v) as i64
}

pub async fn activate(state: &BotState, guild: u64, reason: &str, minutes: Option<u32>, by: Option<u64>) -> Result<(), String> {
    if state.db.get_lockdown(guild as i64).await.map_err(|e| e.to_string())?.is_some() {
        return Err("Un lockdown est déjà actif.".into());
    }
    let cfg = state.config(guild).await;
    let d = state.d();
    let g = GuildId::new(guild);
    let previous = d.cache.guild(g).map(|gg| gg.verification_level);
    let started = now();
    let ends_at = minutes.filter(|m| *m > 0).map(|m| started + m as i64 * 60);

    let mut locked = Vec::new();
    for ch in &cfg.security.lockdown.lock_channels {
        if super::moderation::set_channel_lock(state, g, ChannelId::new(ch.0), true, reason).await.is_ok() {
            locked.push(ch.0.to_string());
        }
    }
    let row = LockdownRow {
        guild_id: guild as i64,
        reason: reason.to_string(),
        started_at: started,
        ends_at,
        previous_verification: previous.map(verification_to_i64),
        locked_channels: serde_json::to_string(&locked).unwrap_or_else(|_| "[]".into()),
    };
    state.db.set_lockdown(&row).await.map_err(|e| e.to_string())?;

    if cfg.security.lockdown.raise_verification {
        if let Err(e) = g.edit(d, EditGuild::new().verification_level(VerificationLevel::Higher).audit_log_reason(reason)).await {
            super::logs::error(state, guild, "lockdown : niveau de vérification", e).await;
        }
    }
    log(
        state,
        LogEntry::new(guild, LogCategory::Antiraid, "lockdown_on", format!("🔒 Lockdown activé : {reason}"))
            .actor(by)
            .details(json!({ "salons_verrouillés": locked.len(), "fin": ends_at.map(|t| format!("<t:{t}:R>")).unwrap_or_else(|| "manuelle".into()) })),
    )
    .await;
    Ok(())
}

pub async fn deactivate(state: &BotState, guild: u64, by: Option<u64>) -> Result<(), String> {
    let Some(row) = state.db.clear_lockdown(guild as i64).await.map_err(|e| e.to_string())? else {
        return Err("Aucun lockdown actif.".into());
    };
    let d = state.d();
    let g = GuildId::new(guild);
    let channels: Vec<String> = serde_json::from_str(&row.locked_channels).unwrap_or_default();
    for c in channels.iter().filter_map(|c| c.parse::<u64>().ok()) {
        let _ = super::moderation::set_channel_lock(state, g, ChannelId::new(c), false, "Fin du lockdown").await;
    }
    if let Some(prev) = row.previous_verification {
        let level = VerificationLevel::from(prev as u8);
        if let Err(e) = g.edit(d, EditGuild::new().verification_level(level).audit_log_reason("Fin du lockdown")).await {
            super::logs::error(state, guild, "lockdown : restauration de la vérification", e).await;
        }
    }
    state.trackers.raid_until.remove(&guild);
    log(state, LogEntry::new(guild, LogCategory::Antiraid, "lockdown_off", "🔓 Lockdown levé").actor(by)).await;
    Ok(())
}
