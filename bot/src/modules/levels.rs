//! Niveaux & XP. XP nécessaire pour passer du niveau n à n+1 : 5n² + 50n + 100.

use nexus_core::{now, GuildConfig, LogCategory};
use nexus_db::LevelRow;
use rand::Rng;
use serde_json::json;
use serenity::all::*;

use super::logs::{log, LogEntry};
use crate::template::render;
use crate::util::{cid, rid, safe_mentions, vars_for};
use crate::BotState;

pub fn xp_for_next(level: i64) -> i64 {
    5 * level * level + 50 * level + 100
}

/// Niveau correspondant à un total d'XP, et XP restante dans le niveau courant.
pub fn level_from_xp(mut xp: i64) -> (i64, i64) {
    let mut level = 0;
    while xp >= xp_for_next(level) {
        xp -= xp_for_next(level);
        level += 1;
    }
    (level, xp)
}

pub async fn on_message(state: &BotState, msg: &Message, cfg: &GuildConfig) {
    let l = &cfg.levels;
    let Some(guild) = msg.guild_id else { return };
    if !l.enabled || msg.author.bot || l.ignored_channels.iter().any(|c| c.0 == msg.channel_id.get()) {
        return;
    }
    let g = guild.get() as i64;
    let u = msg.author.id.get() as i64;
    let t = now();
    let mut row = state
        .db
        .get_level(g, u)
        .await
        .ok()
        .flatten()
        .unwrap_or(LevelRow { guild_id: g, user_id: u, xp: 0, level: 0, messages: 0, last_xp_at: 0 });
    row.messages += 1;
    let mut leveled_up = false;
    if t - row.last_xp_at >= l.cooldown_seconds as i64 {
        let (min, max) = (l.xp_min.min(l.xp_max), l.xp_max.max(l.xp_min));
        row.xp += rand::thread_rng().gen_range(min..=max) as i64;
        row.last_xp_at = t;
        let (new_level, _) = level_from_xp(row.xp);
        if new_level > row.level {
            row.level = new_level;
            leveled_up = true;
        }
    }
    if let Err(e) = state.db.upsert_level(&row).await {
        tracing::warn!("niveaux : {e:#}");
        return;
    }
    if leveled_up {
        level_up(state, msg, cfg, row.level).await;
    }
}

async fn level_up(state: &BotState, msg: &Message, cfg: &GuildConfig, level: i64) {
    let Some(guild) = msg.guild_id else { return };
    let d = state.d();
    let l = &cfg.levels;
    let mut granted = Vec::new();
    for reward in l.rewards.iter().filter(|r| r.level as i64 <= level) {
        let has = msg.member.as_ref().map(|m| m.roles.iter().any(|r| r.get() == reward.role.0)).unwrap_or(false);
        if !has && d.http.add_member_role(guild, msg.author.id, rid(reward.role.0), Some("Récompense de niveau")).await.is_ok() {
            granted.push(format!("<@&{}>", reward.role.0));
        }
    }
    if l.announce {
        let mut vars = vars_for(d, guild, &msg.author);
        vars.level = level;
        let text = render(&l.announce_message, &vars);
        let channel = l.announce_channel.map(|c| cid(c.0)).unwrap_or(msg.channel_id);
        let _ = channel.send_message(d, CreateMessage::new().content(text).allowed_mentions(safe_mentions())).await;
    }
    log(
        state,
        LogEntry::new(guild.get(), LogCategory::Automations, "level_up", format!("Niveau {level} atteint"))
            .user(msg.author.id.get())
            .details(json!({ "récompenses": granted.join(" ") })),
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert_eq!(level_from_xp(0), (0, 0));
        assert_eq!(level_from_xp(99), (0, 99));
        assert_eq!(level_from_xp(100), (1, 0));
        assert_eq!(level_from_xp(100 + 155), (2, 0));
    }
}
