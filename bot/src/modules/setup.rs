//! Configuration de sécurité recommandée en un clic : rôle de quarantaine isolé,
//! salon-piège (honeypot), salon de journaux privé, et seuils anti-raid / anti-nuke éprouvés.
//! Idempotent : les rôles et salons déjà configurés sont réutilisés.

use serenity::all::*;
use serde_json::json;

use super::logs::{log, LogEntry};
use crate::util::{bot_id, cid, rid};
use crate::BotState;
use nexus_core::guild_config::{NukeAction, SecurityAction};
use nexus_core::{LogCategory, Sf};

const REASON: &str = "Le Cartel : sécurité recommandée";

fn bot_access(d: &crate::Discord) -> PermissionOverwrite {
    PermissionOverwrite {
        allow: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES | Permissions::EMBED_LINKS | Permissions::READ_MESSAGE_HISTORY | Permissions::MANAGE_MESSAGES,
        deny: Permissions::empty(),
        kind: PermissionOverwriteType::Member(bot_id(d)),
    }
}

pub async fn apply_recommended(state: &BotState, guild: u64, by: u64) -> Result<Vec<String>, String> {
    let d = state.d();
    let g = GuildId::new(guild);
    let everyone = RoleId::new(guild);
    let mut cfg = (*state.config(guild).await).clone();
    let mut steps = Vec::new();

    // Photographie du cache (aucune référence gardée pendant les appels réseau).
    let (roles, channels): (Vec<RoleId>, Vec<(ChannelId, ChannelType)>) = {
        let gg = d.cache.guild(g).ok_or("Serveur absent du cache, réessayez dans quelques secondes")?;
        (gg.roles.keys().copied().collect(), gg.channels.values().map(|c| (c.id, c.kind)).collect())
    };
    let channel_exists = |c: Option<Sf>| c.map(|c| channels.iter().any(|(id, _)| id.get() == c.0)).unwrap_or(false);

    // 1. Rôle de quarantaine : aucune permission, ne voit aucun salon.
    let mut role_created = false;
    let qrole = match cfg.security.quarantine_role.filter(|r| roles.contains(&rid(r.0))) {
        Some(r) => rid(r.0),
        None => {
            role_created = true;
            let r = g
                .create_role(d, EditRole::new().name("🔒 Quarantaine").colour(0x6b7280).permissions(Permissions::empty()).audit_log_reason(REASON))
                .await
                .map_err(|e| format!("Création du rôle de quarantaine impossible (permission « Gérer les rôles » requise) : {e}"))?;
            steps.push("Rôle « 🔒 Quarantaine » créé".to_string());
            r.id
        }
    };
    cfg.security.quarantine_role = Some(Sf(qrole.get()));

    // Isolation : le rôle de quarantaine ne voit plus aucun salon existant.
    let mut isolated = 0;
    let mut failed = 0;
    for (ch, _) in channels.iter().take(500) {
        let ow = PermissionOverwrite { allow: Permissions::empty(), deny: Permissions::VIEW_CHANNEL, kind: PermissionOverwriteType::Role(qrole) };
        match ch.create_permission(&d.http, ow).await {
            Ok(()) => isolated += 1,
            Err(_) => failed += 1,
        }
    }
    steps.push(format!("Quarantaine isolée de {isolated} salon(s){}", if failed > 0 { format!(" ({failed} inaccessibles au bot)") } else { String::new() }));

    // 2. Salon de quarantaine : seul endroit visible pour les membres isolés.
    let qchannel_overwrites = vec![
        PermissionOverwrite { allow: Permissions::empty(), deny: Permissions::VIEW_CHANNEL, kind: PermissionOverwriteType::Role(everyone) },
        PermissionOverwrite { allow: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES | Permissions::READ_MESSAGE_HISTORY, deny: Permissions::empty(), kind: PermissionOverwriteType::Role(qrole) },
        bot_access(d),
    ];
    if role_created
        && g.create_channel(d, CreateChannel::new("🔒・quarantaine").kind(ChannelType::Text).topic("Membres isolés par la sécurité : un administrateur va examiner votre situation.").permissions(qchannel_overwrites).audit_log_reason(REASON))
        .await
        .is_ok()
    {
        steps.push("Salon « 🔒・quarantaine » créé".to_string());
    }

    // 3. Salon de journaux privé (admins uniquement) pour les alertes.
    let log_channel = match cfg.logs.security.filter(|c| channel_exists(Some(*c))) {
        Some(c) => cid(c.0),
        None => {
            let ow = vec![PermissionOverwrite { allow: Permissions::empty(), deny: Permissions::VIEW_CHANNEL, kind: PermissionOverwriteType::Role(everyone) }, bot_access(d)];
            let c = g
                .create_channel(d, CreateChannel::new("🛡️・sécurité").kind(ChannelType::Text).topic("Alertes de sécurité du Cartel (visible par les administrateurs).").permissions(ow).audit_log_reason(REASON))
                .await
                .map_err(|e| format!("Création du salon de journaux impossible : {e}"))?;
            steps.push("Salon privé « 🛡️・sécurité » créé pour les alertes".to_string());
            c.id
        }
    };
    let lc = Some(Sf(log_channel.get()));
    for slot in [&mut cfg.logs.security, &mut cfg.logs.antiraid, &mut cfg.logs.errors] {
        if !channel_exists(*slot) {
            *slot = lc;
        }
    }

    // 4. Salon-piège (honeypot) : en haut de la liste, signalé clairement.
    if !cfg.honeypot.channels.iter().any(|c| channel_exists(Some(*c))) {
        let ow = vec![
            PermissionOverwrite { allow: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES, deny: Permissions::empty(), kind: PermissionOverwriteType::Role(everyone) },
            PermissionOverwrite { allow: Permissions::empty(), deny: Permissions::VIEW_CHANNEL, kind: PermissionOverwriteType::Role(qrole) },
            bot_access(d),
        ];
        let c = g
            .create_channel(
                d,
                CreateChannel::new("🚫・ne-pas-écrire")
                    .kind(ChannelType::Text)
                    .position(0)
                    .topic("⛔ Salon piège anti-bots : n'écrivez rien ici, tout message entraîne une expulsion immédiate.")
                    .permissions(ow)
                    .audit_log_reason(REASON),
            )
            .await
            .map_err(|e| format!("Création du salon-piège impossible : {e}"))?;
        cfg.honeypot.channels.push(Sf(c.id.get()));
        steps.push(format!("Salon-piège <#{}> créé", c.id.get()));
    }

    // 5. Réglages recommandés (proportionnés : jamais de bannissement automatique).
    let s = &mut cfg.security;
    s.enabled = true;
    s.timeout_minutes = 60;
    s.join_raid.enabled = true;
    s.join_raid.joins = 8;
    s.join_raid.seconds = 10;
    s.join_raid.action = SecurityAction::Quarantine;
    s.join_raid.auto_lockdown = true;
    s.account_age.enabled = true;
    s.account_age.min_days = 3;
    s.account_age.action = SecurityAction::Alert; // un compte récent seul est un signal ambigu
    s.anti_bot.enabled = true;
    s.anti_spam.enabled = true;
    s.anti_spam.max_messages = 6;
    s.anti_spam.seconds = 5;
    s.anti_spam.action = SecurityAction::Timeout;
    s.anti_flood.enabled = true;
    s.anti_mention.enabled = true;
    s.anti_mention.max_mentions = 5;
    s.anti_phishing.enabled = true;
    s.anti_phishing.heuristics = true;
    s.anti_phishing.action = SecurityAction::Quarantine;
    s.anti_invite.enabled = true;
    s.anti_invite.allow_own_server = true;
    s.anti_webhook.enabled = true;
    s.anti_nuke.enabled = true;
    s.anti_nuke.action = NukeAction::StripRoles;
    s.anti_nuke.trigger_lockdown = true;
    s.lockdown.duration_minutes = 15;
    s.lockdown.raise_verification = true;
    let h = &mut cfg.honeypot;
    // Salon clairement signalé : tout message est supprimé et son auteur expulsé immédiatement
    // (les administrateurs et la liste blanche restent exemptés).
    h.enabled = true;
    h.score_threshold = 1;
    h.action = SecurityAction::Kick;
    h.delete_message = true;
    h.watch_reactions = false;
    steps.push("Anti-raid, anti-spam, anti-phishing, anti-nuke et honeypot activés avec les seuils recommandés".to_string());

    cfg.validate().map_err(|e| e.join(", "))?;
    state.save_config(guild, cfg, Some(by)).await.map_err(|e| e.to_string())?;
    match super::honeypot::post_warning(state, guild).await {
        Ok(n) => steps.push(format!("Message d'avertissement publié dans {n} salon(s) piège")),
        Err(e) => steps.push(format!("Avertissement non publié : {e}")),
    }
    log(state, LogEntry::new(guild, LogCategory::Security, "recommended_setup", "Configuration de sécurité recommandée appliquée").actor(by).details(json!({ "étapes": steps.join(" · ") }))).await;
    Ok(steps)
}
