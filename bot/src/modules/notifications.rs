//! Notifications : bienvenue (salon, MP, image, rôles auto), départ, boosts, compteur de membres,
//! modifications de profil.

use nexus_core::{now, GuildConfig, LogCategory};
use nexus_db::StatField;
use serde_json::json;
use serenity::all::*;
use std::time::{Duration, Instant};

use super::logs::{log, LogEntry};
use super::{stats, welcome_image};
use crate::template::render;
use crate::util::{avatar_png, build_embed, cid, rid, safe_mentions, vars_for};
use crate::BotState;

// ------------------------------------------------------------------ bienvenue

pub async fn welcome(state: &BotState, member: &Member, cfg: &GuildConfig) {
    let guild = member.guild_id;
    let d = state.d();
    let user = &member.user;
    let vars = vars_for(d, guild, user);
    let w = &cfg.welcome;

    // Rôles automatiques.
    let roles = if user.bot { &w.bot_autoroles } else { &w.autoroles };
    for r in roles {
        if let Err(e) = d.http.add_member_role(guild, user.id, rid(r.0), Some("Rôle automatique")).await {
            super::logs::error(state, guild.get(), &format!("rôle automatique {}", r.0), e).await;
        }
    }

    if !w.enabled || user.bot {
        return;
    }
    if let Some(ch) = w.channel {
        match build_welcome_message(state, cfg, user, &vars).await {
            Ok(msg) => {
                if let Err(e) = cid(ch.0).send_message(d, msg).await {
                    super::logs::error(state, guild.get(), "message de bienvenue", e).await;
                }
            }
            Err(e) => super::logs::error(state, guild.get(), "image de bienvenue", e).await,
        }
    }
    if w.dm_enabled && !w.dm_message.trim().is_empty() {
        if let Ok(dm) = user.create_dm_channel(d).await {
            let _ = dm.send_message(d, CreateMessage::new().content(render(&w.dm_message, &vars))).await;
        }
    }
}

/// Construit le message de bienvenue (utilisé aussi pour le test depuis le dashboard).
pub async fn build_welcome_message(
    state: &BotState,
    cfg: &GuildConfig,
    user: &User,
    vars: &crate::template::Vars,
) -> anyhow::Result<CreateMessage> {
    let w = &cfg.welcome;
    let avatar = avatar_png(user);
    let mut msg = CreateMessage::new().allowed_mentions(safe_mentions());
    if !w.message.trim().is_empty() {
        msg = msg.content(render(&w.message, vars));
    }
    let mut embed = w.embed.enabled.then(|| build_embed(&w.embed, vars, Some(&avatar)));
    if w.image.enabled {
        let png = welcome_image::generate(&state.http_client, &w.image, vars, &avatar, state.settings.welcome_font_path.as_deref()).await?;
        msg = msg.add_file(CreateAttachment::bytes(png, "welcome.png"));
        embed = Some(embed.unwrap_or_else(|| CreateEmbed::new().color(nexus_core::parse_color(&w.embed.color))).image("attachment://welcome.png"));
    }
    if let Some(e) = embed {
        msg = msg.embed(e);
    }
    Ok(msg)
}

// ------------------------------------------------------------------ départ

pub async fn goodbye(state: &BotState, guild: GuildId, user: &User, cfg: &GuildConfig) {
    let g = &cfg.goodbye;
    if !g.enabled || user.bot {
        return;
    }
    let Some(ch) = g.channel else { return };
    let d = state.d();
    let vars = vars_for(d, guild, user);
    let mut msg = CreateMessage::new().allowed_mentions(CreateAllowedMentions::new());
    if !g.message.trim().is_empty() {
        msg = msg.content(render(&g.message, &vars));
    }
    if g.embed.enabled {
        msg = msg.embed(build_embed(&g.embed, &vars, Some(&avatar_png(user))));
    }
    if let Err(e) = cid(ch.0).send_message(d, msg).await {
        super::logs::error(state, guild.get(), "message de départ", e).await;
    }
}

// ------------------------------------------------------------------ boosts

/// Notifie un boost (dédoublonné sur 5 minutes, car plusieurs évènements peuvent le signaler).
pub async fn boost(state: &BotState, guild: GuildId, user: &User) {
    let key = (guild.get(), user.id.get());
    if let Some(t) = state.trackers.boost_seen.get(&key) {
        if t.elapsed() < Duration::from_secs(300) {
            return;
        }
    }
    state.trackers.boost_seen.insert(key, Instant::now());
    stats::incr(state, guild.get(), StatField::Boosts).await;
    let cfg = state.config(guild.get()).await;
    let d = state.d();
    let vars = vars_for(d, guild, user);
    log(
        state,
        LogEntry::new(guild.get(), LogCategory::Boosts, "boost", format!("{} a boosté le serveur 💜", vars.user_name))
            .user(user.id.get())
            .details(json!({ "boosts": vars.boost_count, "niveau": vars.boost_level })),
    )
    .await;
    let b = &cfg.boost;
    if let Some(role) = b.reward_role {
        let _ = d.http.add_member_role(guild, user.id, rid(role.0), Some("Récompense de boost")).await;
    }
    if !b.enabled {
        return;
    }
    let Some(ch) = b.channel else { return };
    if let Err(e) = cid(ch.0).send_message(d, boost_message(&cfg, user, &vars)).await {
        super::logs::error(state, guild.get(), "notification de boost", e).await;
    }
}

pub fn boost_message(cfg: &GuildConfig, user: &User, vars: &crate::template::Vars) -> CreateMessage {
    let b = &cfg.boost;
    let mut msg = CreateMessage::new().allowed_mentions(safe_mentions());
    if !b.message.trim().is_empty() {
        msg = msg.content(render(&b.message, vars));
    }
    if b.embed.enabled {
        msg = msg.embed(build_embed(&b.embed, vars, Some(&avatar_png(user))));
    }
    msg
}

// ------------------------------------------------------------------ compteur de membres

/// Met à jour le nom du salon compteur (Discord limite à 2 renommages / 10 min : appelé par le planificateur).
pub async fn update_counter(state: &BotState, guild: u64) {
    let cfg = state.config(guild).await;
    if !cfg.counter.enabled {
        return;
    }
    let Some(ch) = cfg.counter.channel else { return };
    let d = state.d();
    let Some(count) = d.cache.guild(GuildId::new(guild)).map(|g| g.member_count) else { return };
    let name = render(&cfg.counter.format, &crate::template::Vars { member_count: count, ..Default::default() });
    let name: String = name.chars().take(100).collect();
    let current = d.cache.guild(GuildId::new(guild)).and_then(|g| g.channels.get(&ChannelId::new(ch.0)).map(|c| c.name.clone()));
    if current.as_deref() == Some(name.as_str()) {
        return;
    }
    if let Err(e) = ChannelId::new(ch.0).edit(d, EditChannel::new().name(name)).await {
        super::logs::error(state, guild, "compteur de membres", e).await;
    }
}

// ------------------------------------------------------------------ modifications de profil

pub async fn member_update(state: &BotState, old: Option<&Member>, event: &GuildMemberUpdateEvent) {
    let guild = event.guild_id;
    let cfg = state.config(guild.get()).await;
    let u = &cfg.member_updates;
    let user = event.user.id.get();

    // Boost : premium_since passe de vide à renseigné (ou très récent si l'ancien état est inconnu).
    if let Some(since) = event.premium_since {
        let newly = match old {
            Some(o) => o.premium_since.is_none(),
            None => now() - since.unix_timestamp() < 120,
        };
        if newly {
            boost(state, guild, &event.user).await;
        }
    }

    let Some(old) = old else { return };
    if u.nicknames && old.nick != event.nick {
        log(
            state,
            LogEntry::new(guild.get(), LogCategory::Members, "nickname", "Pseudo modifié")
                .user(user)
                .details(json!({ "avant": old.nick.clone().unwrap_or_else(|| "—".into()), "après": event.nick.clone().unwrap_or_else(|| "—".into()) })),
        )
        .await;
    }
    if u.roles && old.roles != event.roles {
        let added: Vec<String> = event.roles.iter().filter(|r| !old.roles.contains(r)).map(|r| format!("<@&{r}>")).collect();
        let removed: Vec<String> = old.roles.iter().filter(|r| !event.roles.contains(r)).map(|r| format!("<@&{r}>")).collect();
        if !added.is_empty() || !removed.is_empty() {
            log(
                state,
                LogEntry::new(guild.get(), LogCategory::Members, "roles", "Rôles modifiés")
                    .user(user)
                    .details(json!({ "ajoutés": added.join(" "), "retirés": removed.join(" ") })),
            )
            .await;
        }
    }
    if u.usernames && (old.user.name != event.user.name || old.user.global_name != event.user.global_name) {
        log(
            state,
            LogEntry::new(guild.get(), LogCategory::Members, "username", "Nom d'utilisateur modifié")
                .user(user)
                .details(json!({ "avant": old.user.name, "après": event.user.name })),
        )
        .await;
    }
    if u.avatars && (old.user.avatar != event.user.avatar || old.avatar != event.avatar) {
        log(state, LogEntry::new(guild.get(), LogCategory::Members, "avatar", "Avatar modifié").user(user).details(json!({ "nouvel_avatar": avatar_png(&event.user) }))).await;
    }
}
