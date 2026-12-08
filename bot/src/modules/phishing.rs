//! Détection de liens malveillants : liste de domaines (fichier) + heuristiques.

use regex::Regex;
use std::collections::HashSet;
use std::sync::{LazyLock, RwLock};

static URL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:https?://|www\.)[^\s<>()\x22']+").expect("regex url"));
static INVITE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:discord(?:app)?\.com/invite|discord\.gg|dsc\.gg|discord\.me|invite\.gg)/([a-z0-9-]{2,32})")
        .expect("regex invite")
});

/// Domaines officiels jamais signalés.
const OFFICIAL: &[&str] = &[
    "discord.com",
    "discord.gg",
    "discordapp.com",
    "discordapp.net",
    "discord.media",
    "discord.new",
    "discord.gift",
    "discordstatus.com",
    "discord.dev",
    "steamcommunity.com",
    "steampowered.com",
    "steamstatic.com",
    "epicgames.com",
    "twitch.tv",
    "youtube.com",
    "youtu.be",
    "tenor.com",
    "giphy.com",
    "github.com",
    "google.com",
];

/// Marques souvent usurpées dans les campagnes d'hameçonnage.
const BRANDS: &[&str] = &["discord", "steam", "nitro", "epicgames", "roblox", "twitch"];
const BAIT_WORDS: &[&str] = &["free nitro", "nitro gratuit", "gift", "airdrop", "claim", "steam gift", "3 months", "free skins"];
const SHORTENERS: &[&str] = &["bit.ly", "tinyurl.com", "cutt.ly", "is.gd", "rb.gy", "shorturl.at", "t.ly"];
const IP_LOGGERS: &[&str] = &["grabify.link", "iplogger.org", "iplogger.com", "iplogger.ru", "2no.co", "blasze.com"];

pub struct PhishingDb {
    domains: RwLock<HashSet<String>>,
}

#[derive(Debug, Clone)]
pub struct Verdict {
    pub domain: String,
    pub reason: String,
}

impl PhishingDb {
    pub fn load(path: &str) -> Self {
        let mut set = HashSet::new();
        match std::fs::read_to_string(path) {
            Ok(text) => {
                for line in text.lines() {
                    let l = line.trim().to_lowercase();
                    if !l.is_empty() && !l.starts_with('#') {
                        set.insert(l);
                    }
                }
                tracing::info!("{} domaines malveillants chargés depuis {path}", set.len());
            }
            Err(e) => tracing::warn!("liste anti-phishing introuvable ({path}) : {e}"),
        }
        Self { domains: RwLock::new(set) }
    }

    pub fn len(&self) -> usize {
        self.domains.read().map(|d| d.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Analyse un message. Retourne le premier lien jugé malveillant.
    pub fn check(&self, content: &str, extra: &[String], heuristics: bool) -> Option<Verdict> {
        let lower = content.to_lowercase();
        let has_bait = BAIT_WORDS.iter().any(|w| lower.contains(w)) || lower.contains("@everyone");
        for host in extract_hosts(content) {
            if is_official(&host) {
                continue;
            }
            if self.listed(&host) || extra.iter().any(|d| domain_matches(&host, d.trim().to_lowercase().as_str())) {
                return Some(Verdict { domain: host, reason: "domaine présent dans la liste noire".into() });
            }
            if !heuristics {
                continue;
            }
            if host.starts_with("xn--") || host.contains(".xn--") {
                return Some(Verdict { domain: host, reason: "domaine punycode (caractères trompeurs)".into() });
            }
            if host.split('.').all(|p| p.chars().all(|c| c.is_ascii_digit())) && host.matches('.').count() == 3 {
                return Some(Verdict { domain: host, reason: "lien vers une adresse IP brute".into() });
            }
            let squashed: String = host.replace(['0'], "o").replace(['1', '!'], "i").replace('3', "e").replace('-', "");
            for brand in BRANDS {
                if squashed.contains(brand) {
                    return Some(Verdict { domain: host, reason: format!("imitation de la marque « {brand} »") });
                }
            }
            if has_bait && SHORTENERS.iter().any(|s| domain_matches(&host, s)) {
                return Some(Verdict { domain: host, reason: "lien raccourci associé à un appât".into() });
            }
            if IP_LOGGERS.iter().any(|s| domain_matches(&host, s)) {
                return Some(Verdict { domain: host, reason: "service de traçage d'adresse IP".into() });
            }
        }
        None
    }

    fn listed(&self, host: &str) -> bool {
        let Ok(set) = self.domains.read() else { return false };
        // Teste le domaine et tous ses parents (a.b.evil.com -> b.evil.com -> evil.com).
        let mut h = host;
        loop {
            if set.contains(h) {
                return true;
            }
            match h.find('.') {
                Some(i) if h[i + 1..].contains('.') => h = &h[i + 1..],
                _ => return false,
            }
        }
    }
}

fn is_official(host: &str) -> bool {
    OFFICIAL.iter().any(|o| domain_matches(host, o))
}

/// `host` est-il égal à `domain` ou un de ses sous-domaines ?
pub fn domain_matches(host: &str, domain: &str) -> bool {
    !domain.is_empty() && (host == domain || host.ends_with(&format!(".{domain}")))
}

/// Extrait les noms d'hôte des URLs présentes dans un texte.
pub fn extract_hosts(content: &str) -> Vec<String> {
    URL_RE
        .find_iter(content)
        .filter_map(|m| {
            let raw = m.as_str();
            let rest = raw.split_once("://").map(|(_, r)| r).unwrap_or(raw);
            let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
            // "https://discord.com@evil.com" : l'hôte réel est après le dernier '@'.
            let host_port = authority.rsplit('@').next().unwrap_or("");
            let host = host_port.split(':').next().unwrap_or("").trim_end_matches('.').to_lowercase();
            let host = host.trim_start_matches("www.").to_string();
            (!host.is_empty() && host.contains('.')).then_some(host)
        })
        .collect()
}

/// Codes d'invitation Discord présents dans un texte.
pub fn extract_invites(content: &str) -> Vec<String> {
    INVITE_RE.captures_iter(content).filter_map(|c| c.get(1).map(|m| m.as_str().to_string())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> PhishingDb {
        let set: HashSet<String> = ["evil-scam.com".to_string()].into_iter().collect();
        PhishingDb { domains: RwLock::new(set) }
    }

    #[test]
    fn detects_listed_and_subdomains() {
        let d = db();
        assert!(d.check("go https://evil-scam.com/x", &[], false).is_some());
        assert!(d.check("go https://login.evil-scam.com/x", &[], false).is_some());
        assert!(d.check("https://discord.com/channels/1", &[], true).is_none());
    }

    #[test]
    fn heuristics() {
        let d = db();
        assert!(d.check("free nitro https://disc0rd-gift.ru/claim", &[], true).is_some());
        assert!(d.check("http://192.168.10.12/login", &[], true).is_some());
        assert!(d.check("https://xn--dscord-xxx.com", &[], true).is_some());
        assert!(d.check("regarde https://www.rust-lang.org", &[], true).is_none());
        assert!(d.check("https://discord.com@evil-scam.com/login", &[], false).is_some());
    }

    #[test]
    fn invites() {
        assert_eq!(extract_invites("rejoins discord.gg/abcDEF et https://discord.com/invite/xyz"), vec!["abcDEF", "xyz"]);
    }
}
