//! Honeypot : salons pièges. Avec un seuil > 1, une interaction seule ne déclenche qu'une alerte ;
//! la sanction exige un score cumulé (24 h) atteignant le seuil configuré, nourri par des
//! signaux forts (liens, mentions, compte récent, arrivée récente, récidive).

use nexus_core::{now, LogCategory, SecurityAction};
use serde_json::json;
use serenity::all::*;

use super::logs::{log, LogEntry};
use super::security::{alert, is_whitelisted_member, punish};
use crate::util::{cid, member_permissions, truncate};
use crate::BotState;

struct Hit {
    guild: u64,
    user: u64,
    channel: u64,
    kind: &'static str,
    content: String,
    roles: Vec<RoleId>,
    joined_at: Option<Timestamp>,
}

pub async fn on_message(state: &BotState, msg: &Message) -> bool {
    let Some(guild) = msg.guild_id else { return false };
    if msg.author.bot || msg.webhook_id.is_some() {
        return false;
    }
    let cfg = state.config(guild.get()).await;
    if !cfg.honeypot.enabled || !cfg.honeypot.channels.iter().any(|c| c.0 == msg.channel_id.get()) {
        return false;
    }
    let member = msg.member.as_ref();
    let hit = Hit {
        guild: guild.get(),
        user: msg.author.id.get(),
        channel: msg.channel_id.get(),
        kind: "message",
        content: msg.content.clone(),
        roles: member.map(|m| m.roles.clone()).unwrap_or_default(),
        joined_at: member.and_then(|m| m.joined_at),
    };
    let mentions = msg.mentions.len() + msg.mention_roles.len() + usize::from(msg.mention_everyone);
    // Suppression et sanction en parallèle : réaction immédiate.
    let exempt = is_exempt(state, &cfg, &hit);
    let delete = async {
        if cfg.honeypot.delete_message && !exempt {
            let _ = msg.delete(state.d()).await;
        }
    };
    tokio::join!(delete, process(state, hit, &msg.author, mentions));
    true
}

pub async fn on_reaction(state: &BotState, reaction: &Reaction) {
    let Some(guild) = reaction.guild_id else { return };
    let Some(user_id) = reaction.user_id else { return };
    let cfg = state.config(guild.get()).await;
    if !cfg.honeypot.enabled || !cfg.honeypot.watch_reactions || !cfg.honeypot.channels.iter().any(|c| c.0 == reaction.channel_id.get()) {
        return;
    }
    let d = state.d();
    let Ok(user) = user_id.to_user(d).await else { return };
    if user.bot {
        return;
    }
    let member = reaction.member.clone().or(guild.member(d, user_id).await.ok());
    let hit = Hit {
        guild: guild.get(),
        user: user_id.get(),
        channel: reaction.channel_id.get(),
        kind: "reaction",
        content: reaction.emoji.to_string(),
        roles: member.as_ref().map(|m| m.roles.clone()).unwrap_or_default(),
        joined_at: member.as_ref().and_then(|m| m.joined_at),
    };
    process(state, hit, &user, 0).await;
}

/// Exemptés : liste blanche, créateur, administrateurs, membres et rôles autorisés du honeypot.
fn is_exempt(state: &BotState, cfg: &nexus_core::GuildConfig, hit: &Hit) -> bool {
    let h = &cfg.honeypot;
    h.exempt_users.iter().any(|u| u.0 == hit.user)
        || hit.roles.iter().any(|r| h.exempt_roles.iter().any(|e| e.0 == r.get()))
        || is_whitelisted_member(state, cfg, hit.guild, hit.user, &hit.roles)
        || member_permissions(state.d(), GuildId::new(hit.guild), UserId::new(hit.user), &hit.roles).administrator()
}

/// Publie le message d'avertissement dans chaque salon piège. Renvoie le nombre de salons.
pub async fn post_warning(state: &BotState, guild: u64) -> Result<usize, String> {
    let cfg = state.config(guild).await;
    let h = &cfg.honeypot;
    if h.channels.is_empty() {
        return Err("Aucun salon piège configuré".into());
    }
    let instant = h.score_threshold <= 1;
    let consequence = match (h.action, instant) {
        (SecurityAction::Kick, true) => "sera **immédiatement expulsé du serveur**",
        (SecurityAction::Quarantine, true) => "sera **immédiatement isolé (quarantaine)**",
        (SecurityAction::Timeout, true) => "sera **immédiatement exclu temporairement**",
        (SecurityAction::Alert, _) => "sera **signalé aux administrateurs**",
        (_, false) => "pourra être **sanctionné automatiquement**",
    };
    let what = if h.watch_reactions { "Tout message ou réaction" } else { "Tout message" };
    let deleted = if h.delete_message { " Le message sera supprimé." } else { "" };
    let embed = CreateEmbed::new()
        .title("⛔ NE PAS ÉCRIRE DANS CE SALON")
        .description(format!(
            "Ce salon est un **piège anti-bots**.

{what} posté ici {consequence}.{deleted}

Si vous êtes humain, ignorez simplement ce salon. 🙂"
        ))
        .color(0xef4444)
        .footer(CreateEmbedFooter::new("Le Cartel · Sécurité"));
    let mut sent = 0;
    for c in &h.channels {
        if cid(c.0).send_message(state.d(), CreateMessage::new().embed(embed.clone())).await.is_ok() {
            sent += 1;
        }
    }
    if sent == 0 {
        return Err("Le bot n'a pu écrire dans aucun salon piège (vérifiez ses permissions)".into());
    }
    Ok(sent)
}

async fn process(state: &BotState, hit: Hit, user: &User, mentions: usize) {
    let cfg = state.config(hit.guild).await;
    let h = &cfg.honeypot;
    if is_exempt(state, &cfg, &hit) {
        return;
    }

    // Calcul du score : 1 point pour l'interaction, + signaux forts.
    let mut score: i64 = 1;
    let mut signals: Vec<String> = vec![format!("interaction ({})", hit.kind)];
    let lower = hit.content.to_lowercase();
    if lower.contains("http://") || lower.contains("https://") || !super::phishing::extract_invites(&hit.content).is_empty() {
        score += 2;
        signals.push("contient un lien".into());
    }
    if mentions >= 3 {
        score += 1;
        signals.push(format!("{mentions} mentions"));
    }
    let age_days = (now() - user.id.created_at().unix_timestamp()) / 86_400;
    if age_days < 7 {
        score += 1;
        signals.push(format!("compte créé il y a {age_days} j"));
    }
    if let Some(j) = hit.joined_at {
        if now() - j.unix_timestamp() < 86_400 {
            score += 1;
            signals.push("arrivé il y a moins de 24 h".into());
        }
    }
    let previous = state.db.honeypot_score(hit.guild as i64, hit.user as i64, now() - 86_400).await.unwrap_or(0);
    let total = previous + score;
    if previous > 0 {
        signals.push(format!("récidive (score précédent {previous})"));
    }

    let sanction = total >= h.score_threshold as i64 && h.action != SecurityAction::Alert;
    let action_taken = if sanction {
        punish(state, hit.guild, hit.user, h.action, &format!("Honeypot : score {total}/{}", h.score_threshold)).await
    } else {
        "alerte uniquement".to_string()
    };
    let _ = state
        .db
        .add_honeypot_hit(hit.guild as i64, hit.user as i64, hit.channel as i64, hit.kind, &truncate(&hit.content, 500), score, &signals, &action_taken)
        .await;
    log(
        state,
        LogEntry::new(hit.guild, LogCategory::Security, "honeypot", format!("Interaction dans un salon piège <#{}> — score {total}/{}", hit.channel, h.score_threshold))
            .user(hit.user)
            .details(json!({ "signaux": signals.join(", "), "action": action_taken })),
    )
    .await;
    alert(
        state,
        hit.guild,
        LogCategory::Security,
        "Honeypot déclenché",
        &format!(
            "<@{}> a interagi avec <#{}> ({}).\nScore : **{total}/{}**\nSignaux : {}\nAction : **{action_taken}**",
            hit.user,
            hit.channel,
            hit.kind,
            h.score_threshold,
            signals.join(", ")
        ),
    )
    .await;
}
