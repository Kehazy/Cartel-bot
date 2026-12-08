//! AutoMod : mots interdits, invitations, liens, majuscules, emojis.

use nexus_core::{AutomodAction, GuildConfig, LogCategory};
use regex::Regex;
use serde_json::json;
use serenity::all::*;
use std::sync::LazyLock;

use super::logs::{log, LogEntry};
use super::moderation::{self, ModKind, ModRequest};
use super::phishing::{domain_matches, extract_hosts, extract_invites};
use crate::util::{is_trusted, member_permissions};
use crate::BotState;

static CUSTOM_EMOJI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<a?:\w{2,32}:\d{15,21}>").expect("regex emoji"));

/// Normalise un texte pour la recherche de mots interdits (minuscules, sans accents ni leet basique).
fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | '4' | '@' => 'a',
            'é' | 'è' | 'ê' | 'ë' | '3' => 'e',
            'î' | 'ï' | '1' | '!' => 'i',
            'ô' | 'ö' | '0' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            '$' | '5' => 's',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn count_emojis(s: &str) -> usize {
    let custom = CUSTOM_EMOJI.find_iter(s).count();
    let unicode = s
        .chars()
        .filter(|c| {
            let u = *c as u32;
            (0x1F300..=0x1FAFF).contains(&u) || (0x2600..=0x27BF).contains(&u)
        })
        .count();
    custom + unicode
}

/// Vérifie un message. Retourne la raison de l'infraction si le message enfreint une règle.
pub fn check(cfg: &GuildConfig, content: &str) -> Option<String> {
    let a = &cfg.automod;
    if !a.banned_words.is_empty() {
        let text = normalize(content);
        let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        for banned in &a.banned_words {
            let b = normalize(banned.trim());
            if b.is_empty() {
                continue;
            }
            let hit = if b.contains(' ') { text.contains(&b) } else { words.iter().any(|w| *w == b) };
            if hit {
                return Some("mot interdit".into());
            }
        }
    }
    if a.block_invites && !extract_invites(content).is_empty() {
        return Some("invitation Discord".into());
    }
    if a.block_links {
        for host in extract_hosts(content) {
            if !a.allowed_domains.iter().any(|d| domain_matches(&host, d.trim().to_lowercase().as_str())) {
                return Some(format!("lien non autorisé ({host})"));
            }
        }
    }
    if a.max_caps_percent > 0 {
        let letters: Vec<char> = content.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.len() >= a.caps_min_length as usize {
            let caps = letters.iter().filter(|c| c.is_uppercase()).count();
            if caps * 100 / letters.len() > a.max_caps_percent as usize {
                return Some("abus de majuscules".into());
            }
        }
    }
    if a.max_emojis > 0 && count_emojis(content) > a.max_emojis as usize {
        return Some("trop d'emojis".into());
    }
    None
}

/// Retourne `true` si le message a été supprimé.
pub async fn on_message(state: &BotState, msg: &Message, cfg: &GuildConfig) -> bool {
    let a = &cfg.automod;
    let Some(guild) = msg.guild_id else { return false };
    if !a.enabled || msg.author.bot || a.exempt_channels.iter().any(|c| c.0 == msg.channel_id.get()) {
        return false;
    }
    let roles: Vec<RoleId> = msg.member.as_ref().map(|m| m.roles.clone()).unwrap_or_default();
    if roles.iter().any(|r| a.exempt_roles.iter().any(|e| e.0 == r.get())) {
        return false;
    }
    let d = state.d();
    if is_trusted(d, cfg, guild, msg.author.id, &roles) || member_permissions(d, guild, msg.author.id, &roles).contains(Permissions::MANAGE_MESSAGES) {
        return false;
    }
    let Some(reason) = check(cfg, &msg.content) else { return false };
    let _ = msg.delete(d).await;
    let bot = crate::util::bot_id(d).get();
    let action = match a.action {
        AutomodAction::Delete => "suppression".to_string(),
        AutomodAction::Warn | AutomodAction::Timeout => {
            let req = ModRequest {
                guild: guild.get(),
                target: msg.author.id.get(),
                moderator: bot,
                kind: if a.action == AutomodAction::Warn { ModKind::Warn } else { ModKind::Timeout },
                reason: format!("AutoMod : {reason}"),
                duration_secs: Some(a.timeout_minutes as u64 * 60),
                delete_message_days: 0,
                source: "automod",
            };
            match moderation::execute(state, req).await {
                Ok(_) => format!("{:?}", a.action).to_lowercase(),
                Err(e) => format!("échec : {e}"),
            }
        }
    };
    if let Ok(notice) = msg.channel_id.say(d, format!("<@{}>, ton message a été supprimé ({reason}).", msg.author.id)).await {
        let http = d.http.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(6)).await;
            let _ = notice.delete(&http).await;
        });
    }
    log(
        state,
        LogEntry::new(guild.get(), LogCategory::Automations, "automod", format!("AutoMod : {reason}"))
            .user(msg.author.id.get())
            .details(json!({ "salon": format!("<#{}>", msg.channel_id), "action": action, "contenu": crate::util::truncate(&msg.content, 300) })),
    )
    .await;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banned_words_and_caps() {
        let mut cfg = GuildConfig::default();
        cfg.automod.banned_words = vec!["arnaque".into()];
        cfg.automod.max_caps_percent = 70;
        assert!(check(&cfg, "c'est une 4rn4que").is_some());
        assert!(check(&cfg, "les arnaques").is_none(), "mot entier uniquement");
        assert!(check(&cfg, "BONJOUR TOUT LE MONDE").is_some());
        assert!(check(&cfg, "Bonjour tout le monde").is_none());
    }

    #[test]
    fn links() {
        let mut cfg = GuildConfig::default();
        cfg.automod.block_links = true;
        assert!(check(&cfg, "https://youtube.com/watch?v=1").is_none());
        assert!(check(&cfg, "https://exemple.org").is_some());
    }
}
