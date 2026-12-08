//! Actions de modération, communes aux commandes slash et au dashboard.

use nexus_core::{format_duration, now, LogCategory, ProgressiveAction};
use nexus_db::{SanctionRow, StatField};
use serde::{Deserialize, Serialize};
use serde_json::json;
use serenity::all::*;

use super::logs::{log, LogEntry};
use super::stats;
use crate::util::{check_hierarchy, timestamp_in, truncate};
use crate::BotState;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    Ban,
    Unban,
    Kick,
    Timeout,
    Untimeout,
    Warn,
}

impl ModKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ModKind::Ban => "ban",
            ModKind::Unban => "unban",
            ModKind::Kick => "kick",
            ModKind::Timeout => "timeout",
            ModKind::Untimeout => "untimeout",
            ModKind::Warn => "warn",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ModKind::Ban => "Bannissement",
            ModKind::Unban => "Débannissement",
            ModKind::Kick => "Expulsion",
            ModKind::Timeout => "Exclusion temporaire",
            ModKind::Untimeout => "Fin d'exclusion",
            ModKind::Warn => "Avertissement",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModRequest {
    pub guild: u64,
    pub target: u64,
    pub moderator: u64,
    pub kind: ModKind,
    pub reason: String,
    pub duration_secs: Option<u64>,
    pub delete_message_days: u8,
    pub source: &'static str,
}

/// Exécute une action de modération complète : vérifications, DM, action Discord, historique, journal.
pub async fn execute(state: &BotState, req: ModRequest) -> Result<SanctionRow, String> {
    let d = state.d();
    let g = GuildId::new(req.guild);
    let target = UserId::new(req.target);
    let reason = if req.reason.trim().is_empty() { "Aucune raison fournie".to_string() } else { truncate(req.reason.trim(), 500) };
    let audit_reason = truncate(&format!("{} (par {})", reason, req.moderator), 500);

    if !matches!(req.kind, ModKind::Unban | ModKind::Untimeout) {
        check_hierarchy(d, g, UserId::new(req.moderator), target).await?;
    }
    let cfg = state.config(req.guild).await;
    let guild_name = d.cache.guild(g).map(|x| x.name.clone()).unwrap_or_default();

    // Message privé avant l'action (après un ban/kick, l'utilisateur n'est plus joignable).
    if cfg.moderation.dm_users && matches!(req.kind, ModKind::Ban | ModKind::Kick | ModKind::Timeout | ModKind::Warn) {
        let dur = req.duration_secs.map(|s| format!("\nDurée : {}", format_duration(s))).unwrap_or_default();
        let embed = CreateEmbed::new()
            .title(format!("{} — {}", req.kind.label(), guild_name))
            .description(format!("Raison : {reason}{dur}"))
            .color(0xF59E0B)
            .timestamp(Timestamp::now());
        if let Ok(ch) = target.create_dm_channel(d).await {
            let _ = ch.send_message(d, CreateMessage::new().embed(embed)).await;
        }
    }

    let result = match req.kind {
        ModKind::Ban => g.ban_with_reason(d, target, req.delete_message_days.min(7), &audit_reason).await,
        ModKind::Unban => d.http.remove_ban(g, target, Some(&audit_reason)).await,
        ModKind::Kick => g.kick_with_reason(d, target, &audit_reason).await,
        ModKind::Timeout => {
            let secs = req.duration_secs.unwrap_or(3600).clamp(60, 28 * 86_400) as i64;
            g.edit_member(d, target, EditMember::new().disable_communication_until_datetime(timestamp_in(secs)).audit_log_reason(&audit_reason))
                .await
                .map(|_| ())
        }
        ModKind::Untimeout => g.edit_member(d, target, EditMember::new().enable_communication().audit_log_reason(&audit_reason)).await.map(|_| ()),
        ModKind::Warn => Ok(()),
    };
    result.map_err(|e| format!("Discord a refusé l'action : {e}"))?;

    match req.kind {
        ModKind::Unban => state.db.deactivate_sanctions(req.guild as i64, req.target as i64, "ban").await.ok(),
        ModKind::Untimeout => state.db.deactivate_sanctions(req.guild as i64, req.target as i64, "timeout").await.ok(),
        _ => None,
    };
    let duration = match req.kind {
        ModKind::Timeout => Some(req.duration_secs.unwrap_or(3600) as i64),
        _ => None,
    };
    let row = state
        .db
        .add_sanction(req.guild as i64, req.target as i64, req.moderator as i64, req.kind.as_str(), &reason, duration, req.source)
        .await
        .map_err(|e| e.to_string())?;
    stats::incr(state, req.guild, StatField::ModActions).await;
    log(
        state,
        LogEntry::new(req.guild, LogCategory::Moderation, req.kind.as_str(), format!("{} — {}", req.kind.label(), reason))
            .user(req.target)
            .actor(req.moderator)
            .details(json!({
                "sanction": format!("#{}", row.id),
                "durée": duration.map(|s| format_duration(s as u64)),
                "source": req.source,
            })),
    )
    .await;

    if req.kind == ModKind::Warn {
        progressive(state, req.guild, req.target).await;
    }
    Ok(row)
}

/// Sanctions progressives : appliquées automatiquement quand un palier d'avertissements est atteint.
async fn progressive(state: &BotState, guild: u64, user: u64) {
    let cfg = state.config(guild).await;
    let count = state.db.active_warn_count(guild as i64, user as i64, cfg.moderation.warn_expiry_days).await.unwrap_or(0) as u32;
    let Some(step) = cfg.moderation.progressive.iter().find(|s| s.warns == count) else { return };
    let (kind, dur) = match step.action {
        ProgressiveAction::Timeout => (ModKind::Timeout, Some(step.duration_minutes as u64 * 60)),
        ProgressiveAction::Kick => (ModKind::Kick, None),
        ProgressiveAction::Ban => (ModKind::Ban, None),
    };
    let bot = crate::util::bot_id(state.d()).get();
    let req = ModRequest {
        guild,
        target: user,
        moderator: bot,
        kind,
        reason: format!("Sanction progressive : {count} avertissements"),
        duration_secs: dur,
        delete_message_days: 0,
        source: "progressive",
    };
    if let Err(e) = Box::pin(execute(state, req)).await {
        super::logs::error(state, guild, "sanction progressive", e).await;
    }
}

/// Révoque une sanction depuis le dashboard (désactive un warn, lève un ban/timeout/quarantaine).
pub async fn revoke(state: &BotState, guild: u64, sanction_id: i64, by: u64) -> Result<(), String> {
    let row = state
        .db
        .get_sanction(guild as i64, sanction_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Sanction introuvable")?;
    if !row.active {
        return Err("Cette sanction est déjà inactive.".into());
    }
    let d = state.d();
    let g = GuildId::new(guild);
    let u = UserId::new(row.user_id as u64);
    match row.kind.as_str() {
        "ban" => {
            let _ = d.http.remove_ban(g, u, Some("Sanction révoquée depuis le dashboard")).await;
        }
        "timeout" => {
            let _ = g.edit_member(d, u, EditMember::new().enable_communication()).await;
        }
        "quarantine" => {
            super::security::release(state, guild, u.get(), Some(by)).await?;
        }
        _ => {}
    }
    state.db.set_sanction_active(guild as i64, sanction_id, false).await.map_err(|e| e.to_string())?;
    log(state, LogEntry::new(guild, LogCategory::Moderation, "revoke", format!("Sanction #{sanction_id} ({}) révoquée", row.kind)).user(u.get()).actor(by)).await;
    Ok(())
}

/// Verrouille / déverrouille un salon pour @everyone en conservant les autres permissions.
pub async fn set_channel_lock(state: &BotState, guild: GuildId, channel: ChannelId, lock: bool, reason: &str) -> Result<(), String> {
    let d = state.d();
    let everyone = RoleId::new(guild.get());
    let ch = channel.to_channel(d).await.map_err(|e| e.to_string())?.guild().ok_or("Salon invalide")?;
    let existing = ch.permission_overwrites.iter().find(|o| o.kind == PermissionOverwriteType::Role(everyone));
    let (mut allow, mut deny) = existing.map(|o| (o.allow, o.deny)).unwrap_or((Permissions::empty(), Permissions::empty()));
    let perms = Permissions::SEND_MESSAGES | Permissions::SEND_MESSAGES_IN_THREADS | Permissions::CREATE_PUBLIC_THREADS | Permissions::ADD_REACTIONS;
    if lock {
        deny |= perms;
        allow &= !perms;
    } else {
        deny &= !perms;
    }
    if allow.is_empty() && deny.is_empty() {
        channel.delete_permission(d, PermissionOverwriteType::Role(everyone)).await.map_err(|e| e.to_string())?;
    } else {
        channel
            .create_permission(d, PermissionOverwrite { allow, deny, kind: PermissionOverwriteType::Role(everyone) })
            .await
            .map_err(|e| e.to_string())?;
    }
    log(
        state,
        LogEntry::new(guild.get(), LogCategory::Moderation, if lock { "lock" } else { "unlock" }, format!("Salon <#{channel}> {}", if lock { "verrouillé" } else { "déverrouillé" }))
            .details(json!({ "raison": reason })),
    )
    .await;
    Ok(())
}

/// Suppression en masse de messages récents (< 14 jours) avec filtre optionnel.
pub async fn purge(
    state: &BotState,
    channel: ChannelId,
    amount: u8,
    filter: impl Fn(&Message) -> bool,
) -> Result<usize, String> {
    let d = state.d();
    let limit = now() - 14 * 86_400 + 60;
    let mut collected: Vec<MessageId> = Vec::new();
    let mut before: Option<MessageId> = None;
    for _ in 0..5 {
        let mut b = GetMessages::new().limit(100);
        if let Some(bf) = before {
            b = b.before(bf);
        }
        let batch = channel.messages(d, b).await.map_err(|e| e.to_string())?;
        if batch.is_empty() {
            break;
        }
        before = batch.last().map(|m| m.id);
        for m in &batch {
            if m.timestamp.unix_timestamp() < limit {
                continue;
            }
            if filter(m) {
                collected.push(m.id);
                if collected.len() >= amount as usize {
                    break;
                }
            }
        }
        if collected.len() >= amount as usize || batch.last().map(|m| m.timestamp.unix_timestamp() < limit).unwrap_or(true) {
            break;
        }
    }
    let n = collected.len();
    match n {
        0 => {}
        1 => channel.delete_message(d, collected[0]).await.map_err(|e| e.to_string())?,
        _ => channel.delete_messages(d, &collected).await.map_err(|e| e.to_string())?,
    }
    Ok(n)
}
