use nexus_core::{format_duration, parse_duration};
use serenity::all::*;

use super::{defer, followup, has_permission, respond, respond_embed};
use crate::modules::moderation::{self as modm, ModKind, ModRequest};
use crate::BotState;

struct Args<'a> {
    user: Option<&'a User>,
    strings: Vec<(&'a str, &'a str)>,
    ints: Vec<(&'a str, i64)>,
    bools: Vec<(&'a str, bool)>,
    channel: Option<ChannelId>,
}

impl<'a> Args<'a> {
    fn parse(opts: &'a [ResolvedOption<'a>]) -> Self {
        let mut a = Args { user: None, strings: vec![], ints: vec![], bools: vec![], channel: None };
        for o in opts {
            match &o.value {
                ResolvedValue::User(u, _) => a.user = Some(*u),
                ResolvedValue::String(s) => a.strings.push((o.name, s)),
                ResolvedValue::Integer(i) => a.ints.push((o.name, *i)),
                ResolvedValue::Boolean(b) => a.bools.push((o.name, *b)),
                ResolvedValue::Channel(c) => a.channel = Some(c.id),
                _ => {}
            }
        }
        a
    }
    fn s(&self, name: &str) -> Option<&str> {
        self.strings.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    }
    fn i(&self, name: &str) -> Option<i64> {
        self.ints.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    }
    fn b(&self, name: &str) -> bool {
        self.bools.iter().find(|(n, _)| *n == name).map(|(_, v)| *v).unwrap_or(false)
    }
}

fn required_permission(name: &str) -> Permissions {
    match name {
        "ban" | "unban" => Permissions::BAN_MEMBERS,
        "kick" => Permissions::KICK_MEMBERS,
        "timeout" | "untimeout" | "warn" | "warnings" => Permissions::MODERATE_MEMBERS,
        "clear" | "purge" => Permissions::MANAGE_MESSAGES,
        "slowmode" | "lock" | "unlock" => Permissions::MANAGE_CHANNELS,
        "nick" => Permissions::MANAGE_NICKNAMES,
        _ => Permissions::ADMINISTRATOR,
    }
}

pub async fn handle(state: &BotState, ctx: &Context, cmd: &CommandInteraction) {
    let name = cmd.data.name.as_str();
    if !has_permission(state, cmd, required_permission(name)).await {
        respond(ctx, cmd, "❌ Vous n'avez pas la permission d'utiliser cette commande.", true).await;
        return;
    }
    let guild = cmd.guild_id.expect("vérifié").get();
    let moderator = cmd.user.id.get();
    let options = cmd.data.options();
    let args = Args::parse(&options);
    let reason = args.s("raison").unwrap_or("").to_string();

    let simple = |kind: ModKind, target: u64, duration: Option<u64>, days: u8| ModRequest {
        guild,
        target,
        moderator,
        kind,
        reason: reason.clone(),
        duration_secs: duration,
        delete_message_days: days,
        source: "command",
    };

    match name {
        "ban" | "kick" | "untimeout" | "warn" => {
            let Some(user) = args.user else { return respond(ctx, cmd, "Membre manquant.", true).await };
            let kind = match name {
                "ban" => ModKind::Ban,
                "kick" => ModKind::Kick,
                "untimeout" => ModKind::Untimeout,
                _ => ModKind::Warn,
            };
            defer(ctx, cmd).await;
            let days = args.i("supprimer_jours").unwrap_or(0).clamp(0, 7) as u8;
            match modm::execute(state, simple(kind, user.id.get(), None, days)).await {
                Ok(row) => {
                    let mut text = format!("✅ {} appliqué à **{}** (sanction #{}).", kind.label(), user.name, row.id);
                    if kind == ModKind::Warn {
                        let cfg = state.config(guild).await;
                        let n = state.db.active_warn_count(guild as i64, user.id.get() as i64, cfg.moderation.warn_expiry_days).await.unwrap_or(0);
                        text.push_str(&format!(" Avertissements actifs : **{n}**."));
                    }
                    followup(ctx, cmd, text).await
                }
                Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
            }
        }
        "unban" => {
            let Some(id) = args.s("utilisateur_id").and_then(|s| s.trim().parse::<u64>().ok()).filter(|i| *i > 0) else {
                return respond(ctx, cmd, "❌ ID invalide.", true).await;
            };
            defer(ctx, cmd).await;
            match modm::execute(state, simple(ModKind::Unban, id, None, 0)).await {
                Ok(_) => followup(ctx, cmd, format!("✅ <@{id}> a été débanni.")).await,
                Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
            }
        }
        "timeout" => {
            let Some(user) = args.user else { return respond(ctx, cmd, "Membre manquant.", true).await };
            let Some(secs) = args.s("duree").and_then(parse_duration).filter(|s| *s >= 60 && *s <= 28 * 86_400) else {
                return respond(ctx, cmd, "❌ Durée invalide (entre 1 minute et 28 jours, ex : `30m`, `2h`, `7d`).", true).await;
            };
            defer(ctx, cmd).await;
            match modm::execute(state, simple(ModKind::Timeout, user.id.get(), Some(secs), 0)).await {
                Ok(row) => followup(ctx, cmd, format!("✅ **{}** exclu pour {} (sanction #{}).", user.name, format_duration(secs), row.id)).await,
                Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
            }
        }
        "warnings" => {
            let Some(user) = args.user else { return respond(ctx, cmd, "Membre manquant.", true).await };
            let rows = state.db.list_sanctions(guild as i64, Some(user.id.get() as i64), None, None, 15).await.unwrap_or_default();
            let cfg = state.config(guild).await;
            let warns = state.db.active_warn_count(guild as i64, user.id.get() as i64, cfg.moderation.warn_expiry_days).await.unwrap_or(0);
            let body = if rows.is_empty() {
                "Aucune sanction enregistrée.".to_string()
            } else {
                rows.iter()
                    .map(|r| {
                        format!(
                            "`#{}` **{}**{} — {} • <t:{}:d> par <@{}>",
                            r.id,
                            r.kind,
                            if r.active { "" } else { " *(révoquée)*" },
                            crate::util::truncate(&r.reason, 80),
                            r.created_at,
                            r.moderator_id as u64
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let embed = CreateEmbed::new()
                .title(format!("Sanctions de {}", user.name))
                .description(body)
                .field("Avertissements actifs", warns.to_string(), true)
                .thumbnail(user.face())
                .color(0xF59E0B);
            respond_embed(ctx, cmd, embed, true).await
        }
        "clear" | "purge" => {
            let amount = args.i("nombre").unwrap_or(10).clamp(1, 100) as u8;
            defer(ctx, cmd).await;
            let only_user = args.user.map(|u| u.id);
            let bots = args.b("bots");
            let links = args.b("liens");
            let contains = args.s("contient").map(|s| s.to_lowercase());
            let filter = move |m: &Message| {
                only_user.map(|u| m.author.id == u).unwrap_or(true)
                    && (!bots || m.author.bot)
                    && (!links || m.content.contains("http://") || m.content.contains("https://"))
                    && contains.as_ref().map(|c| m.content.to_lowercase().contains(c)).unwrap_or(true)
            };
            match modm::purge(state, cmd.channel_id, amount, filter).await {
                Ok(n) => {
                    crate::modules::logs::log(
                        state,
                        crate::modules::logs::LogEntry::new(guild, nexus_core::LogCategory::Moderation, name, format!("{n} message(s) supprimé(s) dans <#{}>", cmd.channel_id)).actor(moderator),
                    )
                    .await;
                    followup(ctx, cmd, format!("🧹 {n} message(s) supprimé(s). (Les messages de plus de 14 jours ne peuvent pas être supprimés en masse.)")).await
                }
                Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
            }
        }
        "slowmode" => {
            let secs = args.i("secondes").unwrap_or(0).clamp(0, 21_600) as u16;
            let channel = args.channel.unwrap_or(cmd.channel_id);
            match channel.edit(&ctx.http, EditChannel::new().rate_limit_per_user(secs)).await {
                Ok(_) => {
                    crate::modules::logs::log(
                        state,
                        crate::modules::logs::LogEntry::new(guild, nexus_core::LogCategory::Moderation, "slowmode", format!("Mode lent de <#{channel}> : {secs} s")).actor(moderator),
                    )
                    .await;
                    respond(ctx, cmd, if secs == 0 { format!("✅ Mode lent désactivé dans <#{channel}>.") } else { format!("✅ Mode lent de {secs} s dans <#{channel}>.") }, true).await
                }
                Err(e) => respond(ctx, cmd, format!("❌ {e}"), true).await,
            }
        }
        "lock" | "unlock" => {
            let channel = args.channel.unwrap_or(cmd.channel_id);
            let lock = name == "lock";
            let why = if reason.is_empty() { format!("Par {}", cmd.user.name) } else { reason.clone() };
            match modm::set_channel_lock(state, GuildId::new(guild), channel, lock, &why).await {
                Ok(()) => {
                    if lock {
                        let _ = channel.say(&ctx.http, format!("🔒 Salon verrouillé par l'équipe de modération.{}", if reason.is_empty() { String::new() } else { format!(" Raison : {reason}") })).await;
                    } else {
                        let _ = channel.say(&ctx.http, "🔓 Salon déverrouillé.").await;
                    }
                    respond(ctx, cmd, format!("✅ <#{channel}> {}.", if lock { "verrouillé" } else { "déverrouillé" }), true).await
                }
                Err(e) => respond(ctx, cmd, format!("❌ {e}"), true).await,
            }
        }
        "nick" => {
            let Some(user) = args.user else { return respond(ctx, cmd, "Membre manquant.", true).await };
            let nick = args.s("pseudo").unwrap_or("").trim().to_string();
            let g = GuildId::new(guild);
            if let Err(e) = crate::util::check_hierarchy(state.d(), g, cmd.user.id, user.id).await {
                if cmd.user.id != user.id {
                    return respond(ctx, cmd, format!("❌ {e}"), true).await;
                }
            }
            match g.edit_member(&ctx.http, user.id, EditMember::new().nickname(&nick)).await {
                Ok(_) => {
                    crate::modules::logs::log(
                        state,
                        crate::modules::logs::LogEntry::new(guild, nexus_core::LogCategory::Moderation, "nick", format!("Pseudo modifié : {}", if nick.is_empty() { "réinitialisé" } else { &nick })).user(user.id.get()).actor(moderator),
                    )
                    .await;
                    respond(ctx, cmd, "✅ Pseudo mis à jour.", true).await
                }
                Err(e) => respond(ctx, cmd, format!("❌ {e}"), true).await,
            }
        }
        _ => respond(ctx, cmd, "Commande inconnue.", true).await,
    }
}
