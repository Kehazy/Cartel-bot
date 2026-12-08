use nexus_core::{parse_color, EmbedConfig, GuildConfig, Sf};
use serenity::all::*;

use crate::template::{render, Vars};
use crate::Discord;

pub fn gid(id: u64) -> GuildId {
    GuildId::new(id)
}
pub fn uid(id: u64) -> UserId {
    UserId::new(id)
}
pub fn cid(id: u64) -> ChannelId {
    ChannelId::new(id)
}
pub fn rid(id: u64) -> RoleId {
    RoleId::new(id)
}

pub fn sf_role(s: Sf) -> Option<RoleId> {
    (s.0 != 0).then(|| RoleId::new(s.0))
}
pub fn sf_channel(s: Sf) -> Option<ChannelId> {
    (s.0 != 0).then(|| ChannelId::new(s.0))
}

/// URL d'avatar PNG (taille fixe), ou avatar par défaut.
pub fn avatar_png(user: &User) -> String {
    match &user.avatar {
        Some(hash) => format!("https://cdn.discordapp.com/avatars/{}/{}.png?size=256", user.id, hash),
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (user.id.get() >> 22) % 6),
    }
}

pub fn display_name(user: &User) -> String {
    user.global_name.clone().unwrap_or_else(|| user.name.clone())
}

pub fn timestamp_in(secs: i64) -> Timestamp {
    Timestamp::from_unix_timestamp(nexus_core::now() + secs).unwrap_or_else(|_| Timestamp::now())
}

/// Infos serveur utiles pour les gabarits (depuis le cache).
pub struct GuildInfo {
    pub name: String,
    pub member_count: u64,
    pub boost_count: u64,
    pub boost_level: u8,
    pub owner_id: UserId,
    pub icon: Option<String>,
}

pub fn guild_info(d: &Discord, guild: GuildId) -> Option<GuildInfo> {
    let g = d.cache.guild(guild)?;
    Some(GuildInfo {
        name: g.name.clone(),
        member_count: g.member_count,
        boost_count: g.premium_subscription_count.unwrap_or(0),
        boost_level: u8::from(g.premium_tier),
        owner_id: g.owner_id,
        icon: g.icon_url(),
    })
}

pub fn vars_for(d: &Discord, guild: GuildId, user: &User) -> Vars {
    let info = guild_info(d, guild);
    Vars {
        user_id: user.id.get(),
        user_name: display_name(user),
        user_tag: user.tag(),
        server: info.as_ref().map(|i| i.name.clone()).unwrap_or_default(),
        member_count: info.as_ref().map(|i| i.member_count).unwrap_or(0),
        boost_count: info.as_ref().map(|i| i.boost_count).unwrap_or(0),
        boost_level: info.as_ref().map(|i| i.boost_level).unwrap_or(0),
        level: 0,
    }
}

/// Construit un embed à partir d'une configuration personnalisable.
pub fn build_embed(cfg: &EmbedConfig, vars: &Vars, avatar: Option<&str>) -> CreateEmbed {
    let mut e = CreateEmbed::new().color(parse_color(&cfg.color));
    if !cfg.title.is_empty() {
        e = e.title(truncate(&render(&cfg.title, vars), 256));
    }
    if !cfg.description.is_empty() {
        e = e.description(truncate(&render(&cfg.description, vars), 4000));
    }
    if !cfg.image_url.is_empty() {
        e = e.image(&cfg.image_url);
    }
    if cfg.thumbnail_avatar {
        if let Some(a) = avatar {
            e = e.thumbnail(a);
        }
    }
    if !cfg.footer.is_empty() {
        e = e.footer(CreateEmbedFooter::new(truncate(&render(&cfg.footer, vars), 2048)));
    }
    e.timestamp(Timestamp::now())
}

/// Mentions autorisées : uniquement les utilisateurs (jamais @everyone ni les rôles via les gabarits).
pub fn safe_mentions() -> CreateAllowedMentions {
    CreateAllowedMentions::new().all_users(true).all_roles(false).everyone(false)
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// Position du rôle le plus haut d'un membre.
pub fn top_role_position(guild: &Guild, roles: &[RoleId]) -> u16 {
    roles.iter().filter_map(|r| guild.roles.get(r)).map(|r| r.position).max().unwrap_or(0)
}

/// Vérifie qu'un acteur peut agir sur une cible (hiérarchie des rôles, propriétaire, bot).
pub async fn check_hierarchy(d: &Discord, guild: GuildId, actor: UserId, target: UserId) -> Result<(), String> {
    if actor == target {
        return Err("Vous ne pouvez pas vous sanctionner vous-même.".into());
    }
    let bot_id = crate::util::bot_id(d);
    if target == bot_id {
        return Err("Je ne peux pas me sanctionner moi-même.".into());
    }
    let target_member = guild.member(d, target).await.ok();
    let actor_member = if actor == bot_id { None } else { guild.member(d, actor).await.ok() };
    let bot_member = guild.member(d, bot_id).await.ok();
    let Some(g) = d.cache.guild(guild) else { return Ok(()) };
    if target == g.owner_id {
        return Err("Impossible de sanctionner le propriétaire du serveur.".into());
    }
    let Some(tm) = target_member else { return Ok(()) }; // pas membre : ban/unban possible
    let target_pos = top_role_position(&g, &tm.roles);
    if let Some(bm) = bot_member {
        if top_role_position(&g, &bm.roles) <= target_pos {
            return Err("Mon rôle le plus haut est inférieur ou égal à celui de la cible.".into());
        }
    }
    if let Some(am) = actor_member {
        if actor != g.owner_id && top_role_position(&g, &am.roles) <= target_pos {
            return Err("Votre rôle le plus haut est inférieur ou égal à celui de la cible.".into());
        }
    }
    Ok(())
}

/// Un membre est-il exempté des protections (propriétaire, liste blanche, rôles de confiance) ?
pub fn is_trusted(d: &Discord, cfg: &GuildConfig, guild: GuildId, user: UserId, roles: &[RoleId]) -> bool {
    if user == crate::util::bot_id(d) {
        return true;
    }
    if d.cache.guild(guild).map(|g| g.owner_id == user).unwrap_or(false) {
        return true;
    }
    let s = &cfg.security;
    s.whitelist_users.iter().any(|u| u.0 == user.get()) || roles.iter().any(|r| s.whitelist_roles.iter().any(|w| w.0 == r.get()))
}

/// Permissions effectives d'un membre au niveau serveur (calculées depuis le cache).
pub fn member_permissions(d: &Discord, guild: GuildId, user: UserId, roles: &[RoleId]) -> Permissions {
    let Some(g) = d.cache.guild(guild) else { return Permissions::empty() };
    if g.owner_id == user {
        return Permissions::all();
    }
    let mut p = g.roles.get(&RoleId::new(guild.get())).map(|r| r.permissions).unwrap_or_else(Permissions::empty);
    for r in roles {
        if let Some(role) = g.roles.get(r) {
            p |= role.permissions;
        }
    }
    if p.contains(Permissions::ADMINISTRATOR) {
        return Permissions::all();
    }
    p
}

pub fn bot_id(d: &Discord) -> UserId {
    d.cache.current_user().id
}

pub fn now_ts() -> i64 {
    nexus_core::now()
}
