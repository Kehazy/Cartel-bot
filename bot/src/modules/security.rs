//! Système de sécurité : anti-raid, anti-spam/flood/mention, anti-phishing, anti-invite,
//! anti-webhook, anti-nuke, liste blanche/noire, quarantaine.
//!
//! Garde-fous : aucune action n'est appliquée aux membres de confiance (propriétaire, liste blanche),
//! chaque utilisateur ne peut être sanctionné qu'une fois par fenêtre de 30 s, et le système
//! n'effectue jamais de bannissement automatique de masse (seule la liste noire, explicitement
//! remplie par un administrateur, peut bannir, et uniquement à l'arrivée d'un membre ciblé).

use dashmap::DashMap;
use nexus_core::{now, AntiNukeConfig, BlacklistAction, GuildConfig, LogCategory, NukeAction, SecurityAction};
use nexus_db::StatField;
use serde_json::json;
use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use serenity::all::*;
use serenity::model::guild::audit_log::Action;

use super::logs::{log, LogEntry};
use super::{lockdown, phishing, stats};
use crate::util::{cid, is_trusted, rid, timestamp_in, top_role_position};
use crate::BotState;

/// (instant, empreinte du contenu, salon, message)
type MsgTrace = (Instant, u64, u64, u64);

#[derive(Default)]
pub struct Trackers {
    /// Arrivées récentes par serveur : (instant, utilisateur).
    pub joins: DashMap<u64, VecDeque<(Instant, u64)>>,
    /// Mode raid actif jusqu'à (par serveur).
    pub raid_until: DashMap<u64, Instant>,
    /// Messages récents par (serveur, utilisateur) : (instant, empreinte, salon, message).
    pub messages: DashMap<(u64, u64), VecDeque<MsgTrace>>,
    /// Messages de webhook récents par (serveur, webhook).
    pub webhook_msgs: DashMap<(u64, u64), VecDeque<Instant>>,
    /// Actions sensibles récentes par (serveur, auteur, type).
    pub nuke: DashMap<(u64, u64, &'static str), VecDeque<Instant>>,
    /// Anti double-sanction.
    pub punished: DashMap<(u64, u64), Instant>,
    /// Dédoublonnage des notifications de boost.
    pub boost_seen: DashMap<(u64, u64), Instant>,
}

impl Trackers {
    /// Nettoyage périodique des fenêtres expirées.
    pub fn cleanup(&self) {
        let horizon = Duration::from_secs(3600);
        self.joins.retain(|_, q| {
            q.retain(|(t, _)| t.elapsed() < horizon);
            !q.is_empty()
        });
        self.messages.retain(|_, q| {
            q.retain(|(t, ..)| t.elapsed() < Duration::from_secs(600));
            !q.is_empty()
        });
        self.webhook_msgs.retain(|_, q| {
            q.retain(|t| t.elapsed() < Duration::from_secs(600));
            !q.is_empty()
        });
        self.nuke.retain(|_, q| {
            q.retain(|t| t.elapsed() < horizon);
            !q.is_empty()
        });
        self.raid_until.retain(|_, t| *t > Instant::now());
        self.punished.retain(|_, t| t.elapsed() < Duration::from_secs(60));
        self.boost_seen.retain(|_, t| t.elapsed() < Duration::from_secs(300));
    }

    pub fn raid_active(&self, guild: u64) -> bool {
        self.raid_until.get(&guild).map(|t| *t > Instant::now()).unwrap_or(false)
    }
}

/// Ajoute un évènement dans une fenêtre glissante et retourne le nombre d'occurrences dans la fenêtre.
fn bump(q: &mut VecDeque<Instant>, window: Duration) -> usize {
    let now = Instant::now();
    q.push_back(now);
    while q.front().map(|t| now.duration_since(*t) > window).unwrap_or(false) {
        q.pop_front();
    }
    q.len()
}

// ------------------------------------------------------------------ alertes & sanctions

/// Alerte les administrateurs dans le salon de sécurité (avec mention du rôle d'alerte).
pub async fn alert(state: &BotState, guild: u64, category: LogCategory, title: &str, body: &str) {
    let cfg = state.config(guild).await;
    let Some(ch) = cfg.logs.channel_for(category) else { return };
    let mut msg = CreateMessage::new().embed(
        CreateEmbed::new().title(format!("🚨 {title}")).description(body).color(0xEF4444).timestamp(Timestamp::now()),
    );
    if let Some(role) = cfg.security.alert_role {
        msg = msg
            .content(format!("<@&{}>", role.0))
            .allowed_mentions(CreateAllowedMentions::new().roles(vec![rid(role.0)]));
    }
    if let Err(e) = cid(ch.0).send_message(state.d(), msg).await {
        tracing::warn!("alerte sécurité non envoyée : {e}");
    }
}

/// Applique une action de sécurité proportionnée à un membre. Retourne une description de l'action.
pub async fn punish(state: &BotState, guild: u64, user: u64, action: SecurityAction, reason: &str) -> String {
    let key = (guild, user);
    if let Some(t) = state.trackers.punished.get(&key) {
        if t.elapsed() < Duration::from_secs(30) {
            return "déjà sanctionné récemment".into();
        }
    }
    state.trackers.punished.insert(key, Instant::now());
    let cfg = state.config(guild).await;
    let d = state.d();
    let g = GuildId::new(guild);
    let u = UserId::new(user);
    let res: Result<String, String> = match action {
        SecurityAction::Alert => Ok("alerte".into()),
        SecurityAction::Timeout => {
            let mins = cfg.security.timeout_minutes.max(1) as i64;
            g.edit_member(
                d,
                u,
                EditMember::new().disable_communication_until_datetime(timestamp_in(mins * 60)).audit_log_reason(reason),
            )
            .await
            .map(|_| format!("exclusion temporaire {mins} min"))
            .map_err(|e| e.to_string())
        }
        SecurityAction::Quarantine => match quarantine(state, guild, user, reason).await {
            Ok(()) => Ok("quarantaine".into()),
            Err(e) => Err(e),
        },
        SecurityAction::Kick => g.kick_with_reason(d, u, reason).await.map(|_| "expulsion".into()).map_err(|e| e.to_string()),
    };
    stats::incr(state, guild, StatField::SecurityEvents).await;
    match res {
        Ok(desc) => {
            if action != SecurityAction::Alert {
                let _ = state
                    .db
                    .add_sanction(guild as i64, user as i64, crate::util::bot_id(d).get() as i64, action_kind(action), reason, None, "security")
                    .await;
            }
            desc
        }
        Err(e) => {
            super::logs::error(state, guild, &format!("sanction automatique de {user}"), &e).await;
            format!("échec : {e}")
        }
    }
}

fn action_kind(a: SecurityAction) -> &'static str {
    match a {
        SecurityAction::Alert => "alert",
        SecurityAction::Timeout => "timeout",
        SecurityAction::Quarantine => "quarantine",
        SecurityAction::Kick => "kick",
    }
}

/// Met un membre en quarantaine : sauvegarde ses rôles puis ne lui laisse que le rôle de quarantaine.
/// Sans rôle de quarantaine configuré, applique une exclusion temporaire.
pub async fn quarantine(state: &BotState, guild: u64, user: u64, reason: &str) -> Result<(), String> {
    let cfg = state.config(guild).await;
    let d = state.d();
    let g = GuildId::new(guild);
    let Some(qrole) = cfg.security.quarantine_role else {
        return g
            .edit_member(d, UserId::new(user), EditMember::new().disable_communication_until_datetime(timestamp_in(28 * 86_400 - 60)).audit_log_reason(reason))
            .await
            .map(|_| ())
            .map_err(|e| format!("aucun rôle de quarantaine configuré, exclusion temporaire impossible : {e}"));
    };
    let member = g.member(d, UserId::new(user)).await.map_err(|e| e.to_string())?;
    let (keep, removable) = split_manageable_roles(d, g, &member.roles);
    let mut new_roles = keep;
    new_roles.push(rid(qrole.0));
    state
        .db
        .add_quarantine(guild as i64, user as i64, &removable.iter().map(|r| r.get()).collect::<Vec<_>>(), reason)
        .await
        .map_err(|e| e.to_string())?;
    g.edit_member(d, member.user.id, EditMember::new().roles(new_roles).audit_log_reason(reason))
        .await
        .map_err(|e| e.to_string())?;
    log(
        state,
        LogEntry::new(guild, LogCategory::Security, "quarantine", format!("Membre mis en quarantaine : {reason}"))
            .user(user)
            .details(json!({ "roles_retirés": removable.len() })),
    )
    .await;
    Ok(())
}

/// Libère un membre de quarantaine et restaure ses rôles.
pub async fn release(state: &BotState, guild: u64, user: u64, by: Option<u64>) -> Result<(), String> {
    let cfg = state.config(guild).await;
    let d = state.d();
    let g = GuildId::new(guild);
    let row = state.db.get_quarantine(guild as i64, user as i64).await.map_err(|e| e.to_string())?;
    let previous: Vec<RoleId> = row
        .as_ref()
        .and_then(|r| serde_json::from_str::<Vec<String>>(&r.previous_roles).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|s| s.parse::<u64>().ok())
        .map(RoleId::new)
        .collect();
    if let Ok(member) = g.member(d, UserId::new(user)).await {
        let mut roles: Vec<RoleId> =
            member.roles.iter().copied().filter(|r| Some(r.get()) != cfg.security.quarantine_role.map(|q| q.0)).collect();
        for r in previous {
            if !roles.contains(&r) && d.cache.guild(g).map(|gg| gg.roles.contains_key(&r)).unwrap_or(false) {
                roles.push(r);
            }
        }
        g.edit_member(d, member.user.id, EditMember::new().roles(roles).enable_communication().audit_log_reason("Fin de quarantaine"))
            .await
            .map_err(|e| e.to_string())?;
    }
    state.db.remove_quarantine(guild as i64, user as i64).await.map_err(|e| e.to_string())?;
    state.db.deactivate_sanctions(guild as i64, user as i64, "quarantine").await.ok();
    log(state, LogEntry::new(guild, LogCategory::Security, "quarantine_release", "Membre libéré de la quarantaine").user(user).actor(by))
        .await;
    Ok(())
}

/// Sépare les rôles d'un membre en (à conserver, retirables par le bot).
fn split_manageable_roles(d: &crate::Discord, g: GuildId, roles: &[RoleId]) -> (Vec<RoleId>, Vec<RoleId>) {
    let bot_id = crate::util::bot_id(d);
    let Some(guild) = d.cache.guild(g) else { return (roles.to_vec(), vec![]) };
    let bot_top = guild.members.get(&bot_id).map(|m| top_role_position(&guild, &m.roles)).unwrap_or(0);
    roles.iter().copied().partition(|r| match guild.roles.get(r) {
        Some(role) => role.managed || role.position >= bot_top,
        None => true,
    })
}

// ------------------------------------------------------------------ messages

/// Analyse un message. Retourne `true` s'il a été supprimé / traité (arrêter le traitement).
pub async fn on_message(state: &BotState, msg: &Message, cfg: &GuildConfig) -> bool {
    let Some(guild) = msg.guild_id.map(|g| g.get()) else { return false };
    let s = &cfg.security;
    if !s.enabled {
        return false;
    }
    let d = state.d();

    // Webhooks : détection de spam par webhook.
    if let Some(wh) = msg.webhook_id {
        if s.anti_webhook.enabled {
            let n = {
                let mut q = state.trackers.webhook_msgs.entry((guild, wh.get())).or_default();
                bump(&mut q, Duration::from_secs(s.anti_webhook.seconds as u64))
            };
            if n as u32 > s.anti_webhook.max_messages {
                state.trackers.webhook_msgs.remove(&(guild, wh.get()));
                let deleted = d.http.delete_webhook(wh, Some("Anti-webhook : spam détecté")).await.is_ok();
                log(
                    state,
                    LogEntry::new(guild, LogCategory::Security, "webhook_spam", format!("Spam par webhook dans <#{}>", msg.channel_id))
                        .details(json!({ "webhook": wh.get().to_string(), "supprimé": deleted, "messages": n })),
                )
                .await;
                alert(state, guild, LogCategory::Security, "Webhook abusif", &format!("Un webhook a envoyé {n} messages en {} s dans <#{}>. Il a été supprimé : {deleted}.", s.anti_webhook.seconds, msg.channel_id)).await;
                stats::incr(state, guild, StatField::SecurityEvents).await;
            }
        }
        return false;
    }
    if msg.author.bot {
        return false;
    }
    let roles: Vec<RoleId> = msg.member.as_ref().map(|m| m.roles.clone()).unwrap_or_default();
    if is_trusted(d, cfg, GuildId::new(guild), msg.author.id, &roles) {
        return false;
    }
    let user = msg.author.id.get();

    // Anti-mention de masse.
    if s.anti_mention.enabled {
        let mentions = msg.mentions.iter().filter(|u| u.id != msg.author.id).count() + msg.mention_roles.len();
        if mentions as u32 >= s.anti_mention.max_mentions || (msg.mention_everyone && mentions >= 2) {
            return violation(state, msg, s.anti_mention.action, "anti_mention", &format!("Mentions de masse ({mentions} mentions)"), json!({ "mentions": mentions })).await;
        }
    }

    // Anti-phishing / liens malveillants.
    if s.anti_phishing.enabled {
        if let Some(v) = state.phishing.check(&msg.content, &s.anti_phishing.extra_domains, s.anti_phishing.heuristics) {
            return violation(state, msg, s.anti_phishing.action, "phishing", &format!("Lien malveillant détecté : {}", v.reason), json!({ "domaine": v.domain })).await;
        }
    }

    // Invitations Discord vers d'autres serveurs.
    if s.anti_invite.enabled {
        let codes = phishing::extract_invites(&msg.content);
        if !codes.is_empty() {
            let mut foreign = Vec::new();
            for code in codes.iter().take(3) {
                let own = if s.anti_invite.allow_own_server {
                    match d.http.get_invite(code, false, false, None).await {
                        Ok(inv) => inv.guild.map(|g| g.id.get() == guild).unwrap_or(false),
                        Err(_) => false, // invitation invalide/expirée : considérée comme suspecte
                    }
                } else {
                    false
                };
                if !own {
                    foreign.push(code.clone());
                }
            }
            if !foreign.is_empty() {
                return violation(state, msg, s.anti_invite.action, "invite", "Invitation vers un autre serveur", json!({ "invitations": foreign.join(", ") })).await;
            }
        }
    }

    // Anti-flood : trop de lignes.
    if s.anti_flood.enabled && msg.content.lines().count() as u32 > s.anti_flood.max_lines {
        return violation(state, msg, s.anti_flood.action, "flood", "Message trop long (flood de lignes)", json!({ "lignes": msg.content.lines().count() })).await;
    }

    // Anti-spam (fréquence) + anti-flood (messages identiques).
    let fingerprint = {
        let mut h = DefaultHasher::new();
        msg.content.trim().to_lowercase().hash(&mut h);
        msg.attachments.len().hash(&mut h);
        h.finish()
    };
    let (rate, dupes, recent) = {
        let mut q = state.trackers.messages.entry((guild, user)).or_default();
        let now = Instant::now();
        q.push_back((now, fingerprint, msg.channel_id.get(), msg.id.get()));
        let horizon = Duration::from_secs(s.anti_spam.seconds.max(s.anti_flood.seconds) as u64);
        while q.front().map(|(t, ..)| now.duration_since(*t) > horizon).unwrap_or(false) {
            q.pop_front();
        }
        let rate = q.iter().filter(|(t, ..)| now.duration_since(*t) <= Duration::from_secs(s.anti_spam.seconds as u64)).count();
        let dupes = q
            .iter()
            .filter(|(t, f, ..)| *f == fingerprint && now.duration_since(*t) <= Duration::from_secs(s.anti_flood.seconds as u64))
            .count();
        let recent: Vec<(u64, u64)> = q.iter().map(|(_, _, c, m)| (*c, *m)).collect();
        (rate, dupes, recent)
    };
    let spam = s.anti_spam.enabled && rate as u32 > s.anti_spam.max_messages;
    let flood = s.anti_flood.enabled && !msg.content.trim().is_empty() && dupes as u32 >= s.anti_flood.max_duplicates;
    if spam || flood {
        state.trackers.messages.remove(&(guild, user));
        cleanup_messages(state, &recent).await;
        let (action, kind, label) = if spam {
            (s.anti_spam.action, "spam", format!("Spam : {rate} messages en {} s", s.anti_spam.seconds))
        } else {
            (s.anti_flood.action, "flood", format!("Flood : {dupes} messages identiques"))
        };
        let done = punish(state, guild, user, action, &label).await;
        log(state, LogEntry::new(guild, LogCategory::Security, kind, format!("{label} — action : {done}")).user(user).details(json!({ "salon": format!("<#{}>", msg.channel_id) }))).await;
        return true;
    }
    false
}

async fn violation(state: &BotState, msg: &Message, action: SecurityAction, kind: &str, label: &str, details: serde_json::Value) -> bool {
    let guild = msg.guild_id.map(|g| g.get()).unwrap_or(0);
    let _ = msg.delete(state.d()).await;
    let done = punish(state, guild, msg.author.id.get(), action, label).await;
    let mut details = details;
    if let serde_json::Value::Object(m) = &mut details {
        m.insert("salon".into(), json!(format!("<#{}>", msg.channel_id)));
        m.insert("action".into(), json!(done));
    }
    log(state, LogEntry::new(guild, LogCategory::Security, kind, label.to_string()).user(msg.author.id.get()).details(details)).await;
    true
}

/// Supprime les messages de spam récents (groupés par salon, suppression en masse).
async fn cleanup_messages(state: &BotState, msgs: &[(u64, u64)]) {
    let mut by_channel: std::collections::HashMap<u64, Vec<MessageId>> = Default::default();
    for (c, m) in msgs {
        by_channel.entry(*c).or_default().push(MessageId::new(*m));
    }
    for (c, ids) in by_channel {
        let ch = ChannelId::new(c);
        let res = if ids.len() >= 2 { ch.delete_messages(state.d(), ids.iter().take(100)).await } else { ch.delete_message(state.d(), ids[0]).await };
        if let Err(e) = res {
            tracing::debug!("nettoyage spam : {e}");
        }
    }
}

// ------------------------------------------------------------------ arrivées

pub enum JoinVerdict {
    Allowed,
    /// Le membre a été sanctionné (pas de message de bienvenue).
    Handled,
}

pub async fn on_member_join(state: &BotState, member: &Member, cfg: &GuildConfig) -> JoinVerdict {
    let guild = member.guild_id.get();
    let user = member.user.id.get();
    let s = &cfg.security;
    let d = state.d();
    if !s.enabled {
        return JoinVerdict::Allowed;
    }
    if s.whitelist_users.iter().any(|w| w.0 == user) {
        return JoinVerdict::Allowed;
    }

    // Liste noire (définie manuellement par les administrateurs).
    if s.blacklist_users.iter().any(|b| b.0 == user) {
        let reason = "Utilisateur sur liste noire";
        let res = match s.blacklist_action {
            BlacklistAction::Ban => member.guild_id.ban_with_reason(d, member.user.id, 0, reason).await,
            BlacklistAction::Kick => member.guild_id.kick_with_reason(d, member.user.id, reason).await,
        };
        log(state, LogEntry::new(guild, LogCategory::Security, "blacklist", format!("Membre sur liste noire refusé ({:?})", s.blacklist_action)).user(user).details(json!({ "succès": res.is_ok() }))).await;
        return JoinVerdict::Handled;
    }

    // Bots non autorisés.
    if member.user.bot && s.anti_bot.enabled && !s.anti_bot.allowed_bots.iter().any(|b| b.0 == user) {
        let ok = member.guild_id.kick_with_reason(d, member.user.id, "Anti-bot : bot non autorisé").await.is_ok();
        log(state, LogEntry::new(guild, LogCategory::Security, "unauthorized_bot", format!("Bot non autorisé {} expulsé : {ok}", member.user.name)).user(user)).await;
        alert(state, guild, LogCategory::Security, "Bot non autorisé", &format!("Le bot **{}** (`{user}`) a été ajouté sans être dans la liste autorisée. Expulsé : {ok}.", member.user.name)).await;
        return JoinVerdict::Handled;
    }

    // Détection de raid (arrivées massives).
    let mut raid_triggered = false;
    if s.join_raid.enabled {
        let window = Duration::from_secs(s.join_raid.seconds as u64);
        let recent: Vec<u64> = {
            let mut q = state.trackers.joins.entry(guild).or_default();
            let now = Instant::now();
            q.push_back((now, user));
            while q.front().map(|(t, _)| now.duration_since(*t) > window).unwrap_or(false) {
                q.pop_front();
            }
            q.iter().map(|(_, u)| *u).collect()
        };
        if recent.len() as u32 >= s.join_raid.joins && !state.trackers.raid_active(guild) {
            raid_triggered = true;
            state.trackers.raid_until.insert(guild, Instant::now() + Duration::from_secs(300));
            stats::incr(state, guild, StatField::SecurityEvents).await;
            log(state, LogEntry::new(guild, LogCategory::Antiraid, "raid_detected", format!("Raid détecté : {} arrivées en {} s", recent.len(), s.join_raid.seconds)).details(json!({ "membres": recent.len() }))).await;
            alert(state, guild, LogCategory::Antiraid, "Raid détecté", &format!("**{}** arrivées en {} secondes. Action sur les nouveaux arrivants : {:?}. Lockdown automatique : {}.", recent.len(), s.join_raid.seconds, s.join_raid.action, s.join_raid.auto_lockdown)).await;
            if s.join_raid.auto_lockdown {
                if let Err(e) = lockdown::activate(state, guild, "Raid détecté automatiquement", Some(s.lockdown.duration_minutes), None).await {
                    super::logs::error(state, guild, "lockdown automatique", e).await;
                }
            }
            // Sanction proportionnée des comptes arrivés pendant la fenêtre (jamais de ban).
            if s.join_raid.action != SecurityAction::Alert {
                for u in recent.iter().filter(|u| **u != user) {
                    if !s.whitelist_users.iter().any(|w| w.0 == *u) {
                        punish(state, guild, *u, s.join_raid.action, "Anti-raid : arrivée pendant un raid").await;
                    }
                }
            }
        }
    }
    if raid_triggered || state.trackers.raid_active(guild) {
        if s.join_raid.action != SecurityAction::Alert {
            let done = punish(state, guild, user, s.join_raid.action, "Anti-raid : arrivée pendant un raid").await;
            log(state, LogEntry::new(guild, LogCategory::Antiraid, "raid_join", format!("Arrivée pendant le raid — action : {done}")).user(user)).await;
            return JoinVerdict::Handled;
        }
    } else if let Ok(Some(_)) = state.db.get_lockdown(guild as i64).await {
        // Lockdown actif : action configurée sur chaque nouvel arrivant.
        let action = s.lockdown.action_on_join;
        if action != SecurityAction::Alert {
            let done = punish(state, guild, user, action, "Lockdown actif").await;
            log(state, LogEntry::new(guild, LogCategory::Antiraid, "lockdown_join", format!("Arrivée pendant le lockdown — action : {done}")).user(user)).await;
            return JoinVerdict::Handled;
        }
    }

    // Comptes suspects : récents et/ou sans avatar.
    if s.account_age.enabled && !member.user.bot {
        let age_days = (now() - member.user.id.created_at().unix_timestamp()) / 86_400;
        let young = age_days < s.account_age.min_days as i64;
        let no_avatar = s.account_age.flag_default_avatar && member.user.avatar.is_none();
        if young {
            let reason = format!("Compte suspect : créé il y a {age_days} jour(s){}", if no_avatar { ", sans avatar" } else { "" });
            let done = punish(state, guild, user, s.account_age.action, &reason).await;
            log(state, LogEntry::new(guild, LogCategory::Antiraid, "suspicious_account", format!("{reason} — action : {done}")).user(user).details(json!({ "âge_jours": age_days, "sans_avatar": no_avatar }))).await;
            if s.account_age.action != SecurityAction::Alert {
                return JoinVerdict::Handled;
            }
        }
    }
    JoinVerdict::Allowed
}

// ------------------------------------------------------------------ anti-nuke (journal d'audit)

fn nuke_threshold(n: &AntiNukeConfig, key: &str) -> u32 {
    match key {
        "channel_delete" => n.channel_delete,
        "channel_create" => n.channel_create,
        "role_delete" => n.role_delete,
        "role_create" => n.role_create,
        "ban" => n.bans,
        "kick" => n.kicks,
        "guild_update" => n.guild_updates,
        _ => u32::MAX,
    }
}

pub async fn on_audit_entry(state: &BotState, guild: GuildId, entry: &AuditLogEntry) {
    let g = guild.get();
    let cfg = state.config(g).await;
    let s = &cfg.security;
    if !s.enabled {
        return;
    }
    let d = state.d();
    let actor = entry.user_id;
    let actor_roles: Vec<RoleId> = guild.member(d, actor).await.map(|m| m.roles).unwrap_or_default();
    if is_trusted(d, &cfg, guild, actor, &actor_roles) {
        return;
    }

    // Ajout d'un bot non autorisé : sanction éventuelle de celui qui l'a ajouté.
    if let Action::Member(MemberAction::BotAdd) = entry.action {
        let bot = entry.target_id.map(|t| t.get()).unwrap_or(0);
        if s.anti_bot.enabled && s.anti_bot.punish_adder && !s.anti_bot.allowed_bots.iter().any(|b| b.0 == bot) {
            let done = punish_actor(state, g, actor.get(), s.anti_nuke.action, "A ajouté un bot non autorisé").await;
            log(state, LogEntry::new(g, LogCategory::Security, "bot_adder", format!("Ajout d'un bot non autorisé — action : {done}")).actor(actor.get()).user(bot)).await;
        }
        return;
    }

    // Création de webhooks en rafale.
    if let Action::Webhook(WebhookAction::Create) = entry.action {
        if s.anti_webhook.enabled {
            let n = {
                let mut q = state.trackers.nuke.entry((g, actor.get(), "webhook_create")).or_default();
                bump(&mut q, Duration::from_secs(60))
            };
            if n as u32 > s.anti_webhook.max_creations {
                let removed = purge_webhooks_by(state, guild, actor).await;
                let done = punish_actor(state, g, actor.get(), s.anti_nuke.action, "Création massive de webhooks").await;
                log(state, LogEntry::new(g, LogCategory::Security, "webhook_abuse", format!("{n} webhooks créés en 1 min — {removed} supprimés, action : {done}")).actor(actor.get())).await;
                alert(state, g, LogCategory::Security, "Création massive de webhooks", &format!("<@{actor}> a créé {n} webhooks en une minute. {removed} supprimés. Action : {done}.")).await;
            }
        }
        return;
    }

    if !s.anti_nuke.enabled {
        return;
    }
    let key: &'static str = match entry.action {
        Action::Channel(ChannelAction::Delete) => "channel_delete",
        Action::Channel(ChannelAction::Create) => "channel_create",
        Action::Role(RoleAction::Delete) => "role_delete",
        Action::Role(RoleAction::Create) => "role_create",
        Action::Member(MemberAction::BanAdd) => "ban",
        Action::Member(MemberAction::Kick) => "kick",
        Action::GuildUpdate => "guild_update",
        _ => return,
    };
    let n = {
        let mut q = state.trackers.nuke.entry((g, actor.get(), key)).or_default();
        bump(&mut q, Duration::from_secs(s.anti_nuke.seconds as u64))
    };
    if key == "guild_update" {
        log(state, LogEntry::new(g, LogCategory::Server, "guild_update", "Paramètres du serveur modifiés").actor(actor.get())).await;
    }
    let threshold = nuke_threshold(&s.anti_nuke, key);
    if n as u32 >= threshold {
        state.trackers.nuke.remove(&(g, actor.get(), key));
        stats::incr(state, g, StatField::SecurityEvents).await;
        let done = punish_actor(state, g, actor.get(), s.anti_nuke.action, &format!("Anti-nuke : {n}× {key} en {} s", s.anti_nuke.seconds)).await;
        log(state, LogEntry::new(g, LogCategory::Security, "nuke_attempt", format!("Action destructrice en série détectée : {n}× {key} — action : {done}")).actor(actor.get()).details(json!({ "type": key, "nombre": n }))).await;
        alert(state, g, LogCategory::Security, "Tentative de nuke", &format!("<@{actor}> a effectué **{n}× {key}** en {} s.\nAction appliquée : **{done}**.", s.anti_nuke.seconds)).await;
        if s.anti_nuke.trigger_lockdown {
            let _ = lockdown::activate(state, g, "Tentative de nuke détectée", Some(s.lockdown.duration_minutes), None).await;
        }
    }
}

/// Sanction de l'auteur d'actions destructrices.
async fn punish_actor(state: &BotState, guild: u64, user: u64, action: NukeAction, reason: &str) -> String {
    let d = state.d();
    let g = GuildId::new(guild);
    let u = UserId::new(user);
    match action {
        NukeAction::Alert => "alerte".into(),
        NukeAction::Kick => match g.kick_with_reason(d, u, reason).await {
            Ok(()) => "expulsion".into(),
            Err(e) => format!("échec de l'expulsion : {e}"),
        },
        NukeAction::StripRoles => {
            let Ok(member) = g.member(d, u).await else { return "membre introuvable".into() };
            let (keep, removed) = split_manageable_roles(d, g, &member.roles);
            if removed.is_empty() {
                return "aucun rôle retirable (rôle supérieur au bot ?)".into();
            }
            let _ = state.db.add_quarantine(guild as i64, user as i64, &removed.iter().map(|r| r.get()).collect::<Vec<_>>(), reason).await;
            match g.edit_member(d, u, EditMember::new().roles(keep).audit_log_reason(reason)).await {
                Ok(_) => format!("{} rôle(s) retiré(s)", removed.len()),
                Err(e) => format!("échec du retrait des rôles : {e}"),
            }
        }
    }
}

/// Supprime les webhooks créés par un utilisateur.
async fn purge_webhooks_by(state: &BotState, guild: GuildId, actor: UserId) -> usize {
    let d = state.d();
    let Ok(hooks) = guild.webhooks(d).await else { return 0 };
    let mut n = 0;
    for h in hooks {
        if h.user.as_ref().map(|u| u.id == actor).unwrap_or(false) && d.http.delete_webhook(h.id, Some("Anti-webhook")).await.is_ok() {
            n += 1;
        }
    }
    n
}

/// Vérifie la liste blanche (utilisé par le honeypot et l'automod).
pub fn is_whitelisted_member(state: &BotState, cfg: &GuildConfig, guild: u64, user: u64, roles: &[RoleId]) -> bool {
    is_trusted(state.d(), cfg, GuildId::new(guild), UserId::new(user), roles)
}
