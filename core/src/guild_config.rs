//! Configuration d'un serveur. Stockée en JSON dans `guild_configs`, éditée depuis le dashboard.
//! Chaque section possède des valeurs par défaut sûres (tout est désactivé sauf la journalisation).

use serde::{Deserialize, Serialize};

use crate::Sf;

// ---------------------------------------------------------------- actions

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SecurityAction {
    /// Alerte uniquement, aucune sanction.
    #[default]
    Alert,
    Timeout,
    Quarantine,
    Kick,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlacklistAction {
    #[default]
    Kick,
    Ban,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum NukeAction {
    Alert,
    /// Retire tous les rôles gérables de l'auteur (recommandé).
    #[default]
    StripRoles,
    Kick,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutomodAction {
    #[default]
    Delete,
    Warn,
    Timeout,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProgressiveAction {
    Timeout,
    Kick,
    Ban,
}

// ---------------------------------------------------------------- racine

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GuildConfig {
    pub security: SecurityConfig,
    pub honeypot: HoneypotConfig,
    pub boost: BoostConfig,
    pub welcome: WelcomeConfig,
    pub goodbye: GoodbyeConfig,
    pub counter: CounterConfig,
    pub member_updates: MemberUpdatesConfig,
    pub logs: LogsConfig,
    pub moderation: ModerationConfig,
    pub automod: AutomodConfig,
    pub tickets: TicketsConfig,
    pub suggestions: SuggestionsConfig,
    pub levels: LevelsConfig,
    pub auto_reactions: Vec<AutoReaction>,
    pub giveaways: GiveawaySettings,
    pub verification: VerificationConfig,
}

pub const SECTIONS: &[&str] = &[
    "security",
    "honeypot",
    "boost",
    "welcome",
    "goodbye",
    "counter",
    "member_updates",
    "logs",
    "moderation",
    "automod",
    "tickets",
    "suggestions",
    "levels",
    "auto_reactions",
    "giveaways",
    "verification",
];

// ---------------------------------------------------------------- vérification (processus d'accueil)

/// Les nouveaux membres valident le règlement via un bouton pour obtenir le rôle « vérifié ».
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VerificationConfig {
    pub enabled: bool,
    pub channel: Option<Sf>,
    pub role: Option<Sf>,
    pub title: String,
    pub description: String,
    pub button_label: String,
    pub color: String,
    /// Âge minimum du compte pour pouvoir se vérifier (0 = aucun).
    pub min_account_age_days: u32,
    /// @everyone ne voit plus les salons : seul le rôle vérifié y a accès.
    pub restrict_unverified: bool,
}
impl Default for VerificationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: None,
            role: None,
            title: "✅ Vérification".into(),
            description: "Bienvenue sur **{server}** !

Lis le règlement puis clique sur le bouton ci-dessous pour accéder au serveur.".into(),
            button_label: "J'accepte le règlement".into(),
            color: "#10b981".into(),
            min_account_age_days: 0,
            restrict_unverified: false,
        }
    }
}

// ---------------------------------------------------------------- embeds

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EmbedConfig {
    pub enabled: bool,
    pub title: String,
    pub description: String,
    pub color: String,
    pub image_url: String,
    pub thumbnail_avatar: bool,
    pub footer: String,
}

impl Default for EmbedConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            title: String::new(),
            description: String::new(),
            color: "#8b5cf6".into(),
            image_url: String::new(),
            thumbnail_avatar: true,
            footer: String::new(),
        }
    }
}

/// Convertit `#RRGGBB` en entier. Couleur violette par défaut si invalide.
pub fn parse_color(s: &str) -> u32 {
    u32::from_str_radix(s.trim().trim_start_matches('#'), 16).unwrap_or(0x8B5CF6) & 0xFFFFFF
}

// ---------------------------------------------------------------- sécurité

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    pub enabled: bool,
    pub alert_role: Option<Sf>,
    pub quarantine_role: Option<Sf>,
    pub timeout_minutes: u32,
    pub whitelist_users: Vec<Sf>,
    pub whitelist_roles: Vec<Sf>,
    pub blacklist_users: Vec<Sf>,
    pub blacklist_action: BlacklistAction,
    pub join_raid: JoinRaidConfig,
    pub account_age: AccountAgeConfig,
    pub anti_bot: AntiBotConfig,
    pub anti_spam: AntiSpamConfig,
    pub anti_flood: AntiFloodConfig,
    pub anti_mention: AntiMentionConfig,
    pub anti_phishing: AntiPhishingConfig,
    pub anti_invite: AntiInviteConfig,
    pub anti_webhook: AntiWebhookConfig,
    pub anti_nuke: AntiNukeConfig,
    pub lockdown: LockdownConfig,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            alert_role: None,
            quarantine_role: None,
            timeout_minutes: 60,
            whitelist_users: vec![],
            whitelist_roles: vec![],
            blacklist_users: vec![],
            blacklist_action: BlacklistAction::Kick,
            join_raid: Default::default(),
            account_age: Default::default(),
            anti_bot: Default::default(),
            anti_spam: Default::default(),
            anti_flood: Default::default(),
            anti_mention: Default::default(),
            anti_phishing: Default::default(),
            anti_invite: Default::default(),
            anti_webhook: Default::default(),
            anti_nuke: Default::default(),
            lockdown: Default::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct JoinRaidConfig {
    pub enabled: bool,
    pub joins: u32,
    pub seconds: u32,
    pub action: SecurityAction,
    pub auto_lockdown: bool,
}
impl Default for JoinRaidConfig {
    fn default() -> Self {
        Self { enabled: true, joins: 10, seconds: 10, action: SecurityAction::Timeout, auto_lockdown: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountAgeConfig {
    pub enabled: bool,
    pub min_days: u32,
    pub flag_default_avatar: bool,
    pub action: SecurityAction,
}
impl Default for AccountAgeConfig {
    fn default() -> Self {
        Self { enabled: true, min_days: 3, flag_default_avatar: true, action: SecurityAction::Alert }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiBotConfig {
    pub enabled: bool,
    pub allowed_bots: Vec<Sf>,
    pub punish_adder: bool,
}
impl Default for AntiBotConfig {
    fn default() -> Self {
        Self { enabled: true, allowed_bots: vec![], punish_adder: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiSpamConfig {
    pub enabled: bool,
    pub max_messages: u32,
    pub seconds: u32,
    pub action: SecurityAction,
}
impl Default for AntiSpamConfig {
    fn default() -> Self {
        Self { enabled: true, max_messages: 6, seconds: 5, action: SecurityAction::Timeout }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiFloodConfig {
    pub enabled: bool,
    pub max_duplicates: u32,
    pub seconds: u32,
    pub max_lines: u32,
    pub action: SecurityAction,
}
impl Default for AntiFloodConfig {
    fn default() -> Self {
        Self { enabled: true, max_duplicates: 4, seconds: 20, max_lines: 40, action: SecurityAction::Timeout }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiMentionConfig {
    pub enabled: bool,
    pub max_mentions: u32,
    pub action: SecurityAction,
}
impl Default for AntiMentionConfig {
    fn default() -> Self {
        Self { enabled: true, max_mentions: 6, action: SecurityAction::Timeout }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiPhishingConfig {
    pub enabled: bool,
    pub extra_domains: Vec<String>,
    pub heuristics: bool,
    pub action: SecurityAction,
}
impl Default for AntiPhishingConfig {
    fn default() -> Self {
        Self { enabled: true, extra_domains: vec![], heuristics: true, action: SecurityAction::Timeout }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiInviteConfig {
    pub enabled: bool,
    pub allow_own_server: bool,
    pub action: SecurityAction,
}
impl Default for AntiInviteConfig {
    fn default() -> Self {
        Self { enabled: false, allow_own_server: true, action: SecurityAction::Alert }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiWebhookConfig {
    pub enabled: bool,
    pub max_creations: u32,
    pub max_messages: u32,
    pub seconds: u32,
}
impl Default for AntiWebhookConfig {
    fn default() -> Self {
        Self { enabled: true, max_creations: 3, max_messages: 15, seconds: 10 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AntiNukeConfig {
    pub enabled: bool,
    pub seconds: u32,
    pub channel_delete: u32,
    pub channel_create: u32,
    pub role_delete: u32,
    pub role_create: u32,
    pub bans: u32,
    pub kicks: u32,
    pub guild_updates: u32,
    pub action: NukeAction,
    pub trigger_lockdown: bool,
}
impl Default for AntiNukeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            seconds: 30,
            channel_delete: 3,
            channel_create: 6,
            role_delete: 3,
            role_create: 6,
            bans: 5,
            kicks: 6,
            guild_updates: 4,
            action: NukeAction::StripRoles,
            trigger_lockdown: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LockdownConfig {
    pub duration_minutes: u32,
    pub raise_verification: bool,
    pub lock_channels: Vec<Sf>,
    pub action_on_join: SecurityAction,
}
impl Default for LockdownConfig {
    fn default() -> Self {
        Self { duration_minutes: 15, raise_verification: true, lock_channels: vec![], action_on_join: SecurityAction::Timeout }
    }
}

// ---------------------------------------------------------------- honeypot

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct HoneypotConfig {
    pub enabled: bool,
    pub channels: Vec<Sf>,
    /// Score minimum (cumulé sur 24 h) avant sanction. En dessous : alerte uniquement.
    pub score_threshold: u32,
    pub action: SecurityAction,
    pub delete_message: bool,
    pub watch_reactions: bool,
    pub exempt_users: Vec<Sf>,
    pub exempt_roles: Vec<Sf>,
}
impl Default for HoneypotConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            channels: vec![],
            score_threshold: 3,
            action: SecurityAction::Quarantine,
            delete_message: true,
            watch_reactions: true,
            exempt_users: vec![],
            exempt_roles: vec![],
        }
    }
}

// ---------------------------------------------------------------- notifications

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BoostConfig {
    pub enabled: bool,
    pub channel: Option<Sf>,
    pub message: String,
    pub embed: EmbedConfig,
    pub reward_role: Option<Sf>,
}
impl Default for BoostConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: None,
            message: "{user}".into(),
            embed: EmbedConfig {
                title: "💜 Merci pour le boost !".into(),
                description: "{user.name} vient de booster **{server}** !\nLe serveur compte maintenant **{boost_count}** boosts (niveau {boost_level}).".into(),
                color: "#f472b6".into(),
                ..Default::default()
            },
            reward_role: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WelcomeImageConfig {
    pub enabled: bool,
    pub background_color: String,
    pub accent_color: String,
    pub background_url: String,
    pub title: String,
    pub subtitle: String,
}
impl Default for WelcomeImageConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            background_color: "#0b0b1a".into(),
            accent_color: "#8b5cf6".into(),
            background_url: String::new(),
            title: "Bienvenue {user.name} !".into(),
            subtitle: "Tu es le membre n°{member_count}".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WelcomeConfig {
    pub enabled: bool,
    pub channel: Option<Sf>,
    pub message: String,
    pub embed: EmbedConfig,
    pub image: WelcomeImageConfig,
    pub dm_enabled: bool,
    pub dm_message: String,
    pub autoroles: Vec<Sf>,
    pub bot_autoroles: Vec<Sf>,
}
impl Default for WelcomeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: None,
            message: "Bienvenue {user} !".into(),
            embed: EmbedConfig {
                title: "Bienvenue sur {server} !".into(),
                description: "Salut {user}, nous sommes maintenant **{member_count}** membres. Pense à lire le règlement !".into(),
                ..Default::default()
            },
            image: Default::default(),
            dm_enabled: false,
            dm_message: "Bienvenue sur **{server}**, {user.name} ! Bonne découverte.".into(),
            autoroles: vec![],
            bot_autoroles: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct GoodbyeConfig {
    pub enabled: bool,
    pub channel: Option<Sf>,
    pub message: String,
    pub embed: EmbedConfig,
}
impl Default for GoodbyeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: None,
            message: String::new(),
            embed: EmbedConfig {
                title: "Au revoir 👋".into(),
                description: "**{user.name}** a quitté le serveur. Nous sommes maintenant {member_count}.".into(),
                color: "#64748b".into(),
                ..Default::default()
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CounterConfig {
    pub enabled: bool,
    pub channel: Option<Sf>,
    pub format: String,
}
impl Default for CounterConfig {
    fn default() -> Self {
        Self { enabled: false, channel: None, format: "👥 Membres : {count}".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MemberUpdatesConfig {
    pub nicknames: bool,
    pub roles: bool,
    pub usernames: bool,
    pub avatars: bool,
}
impl Default for MemberUpdatesConfig {
    fn default() -> Self {
        Self { nicknames: true, roles: true, usernames: true, avatars: true }
    }
}

// ---------------------------------------------------------------- logs

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LogsConfig {
    pub moderation: Option<Sf>,
    pub security: Option<Sf>,
    pub antiraid: Option<Sf>,
    pub members: Option<Sf>,
    pub boosts: Option<Sf>,
    pub giveaways: Option<Sf>,
    pub server: Option<Sf>,
    pub automations: Option<Sf>,
    pub errors: Option<Sf>,
}

impl LogsConfig {
    pub fn channel_for(&self, c: crate::LogCategory) -> Option<Sf> {
        use crate::LogCategory::*;
        match c {
            Moderation => self.moderation,
            Security => self.security,
            Antiraid => self.antiraid.or(self.security),
            Members => self.members,
            Boosts => self.boosts,
            Giveaways => self.giveaways,
            Server => self.server,
            Automations => self.automations,
            Errors => self.errors,
        }
    }
}

// ---------------------------------------------------------------- modération

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProgressiveStep {
    pub warns: u32,
    pub action: ProgressiveAction,
    #[serde(default)]
    pub duration_minutes: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ModerationConfig {
    pub mod_roles: Vec<Sf>,
    pub dm_users: bool,
    pub warn_expiry_days: u32,
    pub progressive: Vec<ProgressiveStep>,
}
impl Default for ModerationConfig {
    fn default() -> Self {
        Self {
            mod_roles: vec![],
            dm_users: true,
            warn_expiry_days: 30,
            progressive: vec![
                ProgressiveStep { warns: 3, action: ProgressiveAction::Timeout, duration_minutes: 60 },
                ProgressiveStep { warns: 5, action: ProgressiveAction::Timeout, duration_minutes: 1440 },
                ProgressiveStep { warns: 7, action: ProgressiveAction::Kick, duration_minutes: 0 },
            ],
        }
    }
}

// ---------------------------------------------------------------- automod

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomodConfig {
    pub enabled: bool,
    pub banned_words: Vec<String>,
    pub block_invites: bool,
    pub block_links: bool,
    pub allowed_domains: Vec<String>,
    pub max_caps_percent: u32,
    pub caps_min_length: u32,
    pub max_emojis: u32,
    pub action: AutomodAction,
    pub timeout_minutes: u32,
    pub exempt_roles: Vec<Sf>,
    pub exempt_channels: Vec<Sf>,
}
impl Default for AutomodConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            banned_words: vec![],
            block_invites: false,
            block_links: false,
            allowed_domains: vec!["youtube.com".into(), "youtu.be".into(), "tenor.com".into()],
            max_caps_percent: 0,
            caps_min_length: 12,
            max_emojis: 0,
            action: AutomodAction::Delete,
            timeout_minutes: 10,
            exempt_roles: vec![],
            exempt_channels: vec![],
        }
    }
}

// ---------------------------------------------------------------- tickets / suggestions / niveaux

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketsConfig {
    pub enabled: bool,
    pub category: Option<Sf>,
    pub support_roles: Vec<Sf>,
    pub log_channel: Option<Sf>,
    pub panel_title: String,
    pub panel_description: String,
    pub button_label: String,
    pub welcome_message: String,
    pub max_open_per_user: u32,
}
impl Default for TicketsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            category: None,
            support_roles: vec![],
            log_channel: None,
            panel_title: "🎫 Support".into(),
            panel_description: "Besoin d'aide ? Clique sur le bouton ci-dessous pour ouvrir un ticket privé avec l'équipe.".into(),
            button_label: "Ouvrir un ticket".into(),
            welcome_message: "Bonjour {user}, explique ta demande ici. L'équipe va te répondre rapidement.".into(),
            max_open_per_user: 1,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SuggestionsConfig {
    pub enabled: bool,
    pub channel: Option<Sf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LevelReward {
    pub level: u32,
    pub role: Sf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelsConfig {
    pub enabled: bool,
    pub xp_min: u32,
    pub xp_max: u32,
    pub cooldown_seconds: u32,
    pub announce: bool,
    pub announce_channel: Option<Sf>,
    pub announce_message: String,
    pub rewards: Vec<LevelReward>,
    pub ignored_channels: Vec<Sf>,
}
impl Default for LevelsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            xp_min: 15,
            xp_max: 25,
            cooldown_seconds: 60,
            announce: true,
            announce_channel: None,
            announce_message: "🎉 Bravo {user}, tu passes au niveau **{level}** !".into(),
            rewards: vec![],
            ignored_channels: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AutoReaction {
    pub channel: Option<Sf>,
    pub trigger: String,
    pub emojis: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct GiveawaySettings {
    pub color: String,
    pub manager_role: Option<Sf>,
    pub dm_winners: bool,
}
impl Default for GiveawaySettings {
    fn default() -> Self {
        Self { color: "#8b5cf6".into(), manager_role: None, dm_winners: true }
    }
}

// ---------------------------------------------------------------- validation

fn check_len(errors: &mut Vec<String>, field: &str, value: &str, max: usize) {
    if value.chars().count() > max {
        errors.push(format!("{field} : {max} caractères maximum"));
    }
}

fn check_range(errors: &mut Vec<String>, field: &str, v: u32, min: u32, max: u32) {
    if v < min || v > max {
        errors.push(format!("{field} : doit être entre {min} et {max}"));
    }
}

fn check_embed(errors: &mut Vec<String>, field: &str, e: &EmbedConfig) {
    check_len(errors, &format!("{field}.title"), &e.title, 256);
    check_len(errors, &format!("{field}.description"), &e.description, 4000);
    check_len(errors, &format!("{field}.footer"), &e.footer, 2048);
    check_url(errors, &format!("{field}.image_url"), &e.image_url);
}

fn check_url(errors: &mut Vec<String>, field: &str, v: &str) {
    if !v.is_empty() && !(v.starts_with("https://") && v.len() <= 1024) {
        errors.push(format!("{field} : doit être une URL https:// valide"));
    }
}

impl GuildConfig {
    /// Vérifie les bornes de toutes les valeurs. Retourne la liste des erreurs lisibles.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut e = Vec::new();
        let s = &self.security;
        check_range(&mut e, "security.timeout_minutes", s.timeout_minutes, 1, 40_320);
        check_range(&mut e, "security.join_raid.joins", s.join_raid.joins, 2, 500);
        check_range(&mut e, "security.join_raid.seconds", s.join_raid.seconds, 1, 600);
        check_range(&mut e, "security.account_age.min_days", s.account_age.min_days, 0, 365);
        check_range(&mut e, "security.anti_spam.max_messages", s.anti_spam.max_messages, 2, 100);
        check_range(&mut e, "security.anti_spam.seconds", s.anti_spam.seconds, 1, 120);
        check_range(&mut e, "security.anti_flood.max_duplicates", s.anti_flood.max_duplicates, 2, 50);
        check_range(&mut e, "security.anti_flood.seconds", s.anti_flood.seconds, 1, 600);
        check_range(&mut e, "security.anti_flood.max_lines", s.anti_flood.max_lines, 5, 500);
        check_range(&mut e, "security.anti_mention.max_mentions", s.anti_mention.max_mentions, 2, 100);
        check_range(&mut e, "security.anti_webhook.max_creations", s.anti_webhook.max_creations, 1, 50);
        check_range(&mut e, "security.anti_webhook.max_messages", s.anti_webhook.max_messages, 2, 200);
        check_range(&mut e, "security.anti_webhook.seconds", s.anti_webhook.seconds, 1, 300);
        let n = &s.anti_nuke;
        check_range(&mut e, "security.anti_nuke.seconds", n.seconds, 5, 3600);
        for (f, v) in [
            ("channel_delete", n.channel_delete),
            ("channel_create", n.channel_create),
            ("role_delete", n.role_delete),
            ("role_create", n.role_create),
            ("bans", n.bans),
            ("kicks", n.kicks),
            ("guild_updates", n.guild_updates),
        ] {
            check_range(&mut e, &format!("security.anti_nuke.{f}"), v, 1, 100);
        }
        check_range(&mut e, "security.lockdown.duration_minutes", s.lockdown.duration_minutes, 1, 10_080);
        for d in &s.anti_phishing.extra_domains {
            check_len(&mut e, "security.anti_phishing.extra_domains", d, 253);
        }
        if s.whitelist_users.len() + s.blacklist_users.len() > 2000 {
            e.push("security : listes trop longues (2000 max)".into());
        }
        check_range(&mut e, "honeypot.score_threshold", self.honeypot.score_threshold, 1, 20);
        if self.honeypot.channels.len() > 25 {
            e.push("honeypot.channels : 25 salons maximum".into());
        }

        check_len(&mut e, "boost.message", &self.boost.message, 2000);
        check_embed(&mut e, "boost.embed", &self.boost.embed);
        check_len(&mut e, "welcome.message", &self.welcome.message, 2000);
        check_len(&mut e, "welcome.dm_message", &self.welcome.dm_message, 2000);
        check_embed(&mut e, "welcome.embed", &self.welcome.embed);
        check_len(&mut e, "welcome.image.title", &self.welcome.image.title, 80);
        check_len(&mut e, "welcome.image.subtitle", &self.welcome.image.subtitle, 120);
        check_url(&mut e, "welcome.image.background_url", &self.welcome.image.background_url);
        if self.welcome.autoroles.len() > 10 || self.welcome.bot_autoroles.len() > 10 {
            e.push("welcome.autoroles : 10 rôles maximum".into());
        }
        check_len(&mut e, "goodbye.message", &self.goodbye.message, 2000);
        check_embed(&mut e, "goodbye.embed", &self.goodbye.embed);
        check_len(&mut e, "counter.format", &self.counter.format, 90);

        check_range(&mut e, "moderation.warn_expiry_days", self.moderation.warn_expiry_days, 0, 3650);
        if self.moderation.progressive.len() > 10 {
            e.push("moderation.progressive : 10 paliers maximum".into());
        }
        for p in &self.moderation.progressive {
            check_range(&mut e, "moderation.progressive.warns", p.warns, 1, 100);
            if p.action == ProgressiveAction::Timeout {
                check_range(&mut e, "moderation.progressive.duration_minutes", p.duration_minutes, 1, 40_320);
            }
        }

        let v = &self.verification;
        check_len(&mut e, "verification.title", &v.title, 256);
        check_len(&mut e, "verification.description", &v.description, 4000);
        check_len(&mut e, "verification.button_label", &v.button_label, 80);
        check_range(&mut e, "verification.min_account_age_days", v.min_account_age_days, 0, 3650);
        if v.button_label.trim().is_empty() {
            e.push("verification.button_label : texte requis".into());
        }

        let a = &self.automod;
        if a.banned_words.len() > 500 {
            e.push("automod.banned_words : 500 mots maximum".into());
        }
        for w in &a.banned_words {
            check_len(&mut e, "automod.banned_words", w, 100);
        }
        check_range(&mut e, "automod.max_caps_percent", a.max_caps_percent, 0, 100);
        check_range(&mut e, "automod.max_emojis", a.max_emojis, 0, 100);
        check_range(&mut e, "automod.timeout_minutes", a.timeout_minutes, 1, 40_320);

        let t = &self.tickets;
        check_len(&mut e, "tickets.panel_title", &t.panel_title, 256);
        check_len(&mut e, "tickets.panel_description", &t.panel_description, 4000);
        check_len(&mut e, "tickets.button_label", &t.button_label, 80);
        check_len(&mut e, "tickets.welcome_message", &t.welcome_message, 2000);
        check_range(&mut e, "tickets.max_open_per_user", t.max_open_per_user, 1, 10);

        let l = &self.levels;
        check_range(&mut e, "levels.xp_min", l.xp_min, 1, 1000);
        check_range(&mut e, "levels.xp_max", l.xp_max, 1, 1000);
        if l.xp_min > l.xp_max {
            e.push("levels : xp_min doit être ≤ xp_max".into());
        }
        check_range(&mut e, "levels.cooldown_seconds", l.cooldown_seconds, 0, 3600);
        check_len(&mut e, "levels.announce_message", &l.announce_message, 2000);
        if l.rewards.len() > 50 {
            e.push("levels.rewards : 50 récompenses maximum".into());
        }

        if self.auto_reactions.len() > 50 {
            e.push("auto_reactions : 50 règles maximum".into());
        }
        for r in &self.auto_reactions {
            check_len(&mut e, "auto_reactions.trigger", &r.trigger, 100);
            if r.emojis.is_empty() || r.emojis.len() > 10 {
                e.push("auto_reactions.emojis : entre 1 et 10 emojis".into());
            }
            if r.channel.is_none() && r.trigger.trim().is_empty() {
                e.push("auto_reactions : un salon ou un déclencheur est requis".into());
            }
        }
        if e.is_empty() {
            Ok(())
        } else {
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_without_verification_loads() {
        // Configurations enregistrées avant l'ajout de la vérification.
        let mut v = serde_json::to_value(GuildConfig::default()).unwrap();
        v.as_object_mut().unwrap().remove("verification");
        let cfg: GuildConfig = serde_json::from_value(v).unwrap();
        assert!(!cfg.verification.enabled);
        assert!(cfg.validate().is_ok());
        let mut bad = cfg.clone();
        bad.verification.button_label = "  ".into();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn default_is_valid() {
        assert!(GuildConfig::default().validate().is_ok());
    }

    #[test]
    fn partial_json_fills_defaults() {
        let cfg: GuildConfig = serde_json::from_str(r#"{"welcome":{"enabled":true,"channel":"123"}}"#).unwrap();
        assert!(cfg.welcome.enabled);
        assert_eq!(cfg.welcome.channel, Some(Sf(123)));
        assert_eq!(cfg.security.join_raid.joins, 10);
    }

    #[test]
    fn invalid_values_rejected() {
        let mut cfg = GuildConfig::default();
        cfg.levels.xp_min = 50;
        cfg.levels.xp_max = 10;
        cfg.welcome.image.background_url = "javascript:alert(1)".into();
        let errs = cfg.validate().unwrap_err();
        assert!(errs.len() >= 2);
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("#ff0000"), 0xFF0000);
        assert_eq!(parse_color("nope"), 0x8B5CF6);
    }
}
