use nexus_core::parse_duration;
use serenity::all::*;

use super::{defer, followup, has_permission, respond, respond_embed};
use crate::modules::{giveaways, levels, lockdown, security, suggestions, tickets};
use crate::BotState;

fn sub<'a>(opts: &'a [ResolvedOption<'a>]) -> Option<(&'a str, &'a [ResolvedOption<'a>])> {
    opts.first().and_then(|o| match &o.value {
        ResolvedValue::SubCommand(inner) => Some((o.name, inner.as_slice())),
        _ => None,
    })
}

fn get_str<'a>(opts: &'a [ResolvedOption<'a>], name: &str) -> Option<&'a str> {
    opts.iter().find(|o| o.name == name).and_then(|o| if let ResolvedValue::String(s) = o.value { Some(s) } else { None })
}
fn get_int(opts: &[ResolvedOption<'_>], name: &str) -> Option<i64> {
    opts.iter().find(|o| o.name == name).and_then(|o| if let ResolvedValue::Integer(i) = o.value { Some(i) } else { None })
}
fn get_user<'a>(opts: &'a [ResolvedOption<'a>], name: &str) -> Option<&'a User> {
    opts.iter().find(|o| o.name == name).and_then(|o| if let ResolvedValue::User(u, _) = o.value { Some(u) } else { None })
}
fn get_channel(opts: &[ResolvedOption<'_>], name: &str) -> Option<ChannelId> {
    opts.iter().find(|o| o.name == name).and_then(|o| if let ResolvedValue::Channel(c) = o.value { Some(c.id) } else { None })
}
fn get_role(opts: &[ResolvedOption<'_>], name: &str) -> Option<RoleId> {
    opts.iter().find(|o| o.name == name).and_then(|o| if let ResolvedValue::Role(r) = o.value { Some(r.id) } else { None })
}

pub async fn handle(state: &BotState, ctx: &Context, cmd: &CommandInteraction) {
    let guild = cmd.guild_id.expect("vérifié");
    let g = guild.get();
    let options = cmd.data.options();
    match cmd.data.name.as_str() {
        "giveaway" => {
            if !has_permission(state, cmd, Permissions::MANAGE_GUILD).await {
                return respond(ctx, cmd, "❌ Permission insuffisante.", true).await;
            }
            let Some((name, o)) = sub(&options) else { return };
            match name {
                "start" => {
                    let Some(secs) = get_str(o, "duree").and_then(parse_duration) else {
                        return respond(ctx, cmd, "❌ Durée invalide (ex : `30m`, `2h`, `3d`).", true).await;
                    };
                    defer(ctx, cmd).await;
                    let input = giveaways::GiveawayInput {
                        guild: g,
                        channel: get_channel(o, "salon").unwrap_or(cmd.channel_id).get(),
                        host: cmd.user.id.get(),
                        prize: get_str(o, "recompense").unwrap_or("").to_string(),
                        description: get_str(o, "description").unwrap_or("").to_string(),
                        winners: get_int(o, "gagnants").unwrap_or(1).clamp(1, 50) as u32,
                        duration_secs: secs,
                        required_role: get_role(o, "role_requis").map(|r| r.get()),
                        min_account_age_days: get_int(o, "age_compte_min").unwrap_or(0).max(0) as u32,
                        min_level: get_int(o, "niveau_min").unwrap_or(0).max(0) as u32,
                    };
                    match giveaways::create(state, input).await {
                        Ok(row) => followup(ctx, cmd, format!("✅ Giveaway #{} lancé dans <#{}> !", row.id, row.channel_id as u64)).await,
                        Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
                    }
                }
                "end" | "reroll" | "verify" => {
                    let id = get_int(o, "id").unwrap_or(0);
                    let Ok(Some(row)) = state.db.get_giveaway(id).await else { return respond(ctx, cmd, "❌ Giveaway introuvable.", true).await };
                    if row.guild_id as u64 != g {
                        return respond(ctx, cmd, "❌ Giveaway introuvable.", true).await;
                    }
                    if name == "verify" {
                        let Some(seed) = row.public_seed() else {
                            return respond(ctx, cmd, format!("⏳ Giveaway en cours. Engagement publié : `{}`. La graine sera révélée à la fin.", row.commitment), true).await;
                        };
                        let entries = state.db.giveaway_entries(id).await.unwrap_or_default();
                        let recomputed = giveaways::draw(seed, &entries, row.winners_count as usize, 0);
                        let ok_commit = giveaways::verify_commitment(seed, &row.commitment);
                        let original: Vec<u64> = row.winner_ids().into_iter().take(row.winners_count as usize).collect();
                        let embed = CreateEmbed::new()
                            .title(format!("🔎 Vérification du giveaway #{id}"))
                            .description(format!(
                                "**Engagement** : `{}`\n**Graine révélée** : `{seed}`\n**SHA-256(graine) = engagement** : {}\n**Participants** : {}\n**Tirage recalculé identique** : {}\n\nAlgorithme : participants triés par ID ; tour *i* : `SHA256(graine ‖ \"nexus-draw\" ‖ i)`, 8 premiers octets modulo le nombre restant.",
                                row.commitment,
                                if ok_commit { "✅" } else { "❌" },
                                entries.len(),
                                if recomputed == original { "✅" } else { "⚠️ (relances effectuées ou participants modifiés)" }
                            ))
                            .color(0x8B5CF6);
                        return respond_embed(ctx, cmd, embed, true).await;
                    }
                    defer(ctx, cmd).await;
                    let res = if name == "end" {
                        giveaways::end(state, id, Some(cmd.user.id.get())).await.map(|_| "✅ Giveaway terminé.".to_string())
                    } else {
                        let n = get_int(o, "gagnants").unwrap_or(1) as u32;
                        giveaways::reroll(state, id, n, Some(cmd.user.id.get())).await.map(|w| format!("✅ Nouveau(x) gagnant(s) : {}", w.iter().map(|u| format!("<@{u}>")).collect::<Vec<_>>().join(", ")))
                    };
                    followup(ctx, cmd, res.unwrap_or_else(|e| format!("❌ {e}"))).await
                }
                "list" => {
                    let rows = state.db.list_giveaways(g as i64, 10).await.unwrap_or_default();
                    let body = if rows.is_empty() {
                        "Aucun giveaway.".to_string()
                    } else {
                        rows.iter().map(|r| format!("`#{}` **{}** — {} • fin <t:{}:R>", r.id, crate::util::truncate(&r.prize, 60), r.status, r.ends_at)).collect::<Vec<_>>().join("\n")
                    };
                    respond_embed(ctx, cmd, CreateEmbed::new().title("🎉 Giveaways récents").description(body).color(0x8B5CF6), true).await
                }
                _ => {}
            }
        }
        "lockdown" => {
            if !has_permission(state, cmd, Permissions::ADMINISTRATOR).await {
                return respond(ctx, cmd, "❌ Réservé aux administrateurs.", true).await;
            }
            let Some((name, o)) = sub(&options) else { return };
            defer(ctx, cmd).await;
            let res = if name == "on" {
                let minutes = get_int(o, "minutes").map(|m| m as u32).unwrap_or_else(|| 0);
                let reason = get_str(o, "raison").unwrap_or("Lockdown manuel");
                lockdown::activate(state, g, reason, (minutes > 0).then_some(minutes), Some(cmd.user.id.get())).await.map(|_| "🔒 Lockdown activé.".to_string())
            } else {
                lockdown::deactivate(state, g, Some(cmd.user.id.get())).await.map(|_| "🔓 Lockdown levé.".to_string())
            };
            followup(ctx, cmd, res.unwrap_or_else(|e| format!("❌ {e}"))).await
        }
        "quarantine" => {
            if !has_permission(state, cmd, Permissions::MODERATE_MEMBERS).await {
                return respond(ctx, cmd, "❌ Permission insuffisante.", true).await;
            }
            let Some((name, o)) = sub(&options) else { return };
            let Some(user) = get_user(o, "membre") else { return };
            defer(ctx, cmd).await;
            if name == "add" {
                if let Err(e) = crate::util::check_hierarchy(state.d(), guild, cmd.user.id, user.id).await {
                    return followup(ctx, cmd, format!("❌ {e}")).await;
                }
                let reason = get_str(o, "raison").unwrap_or("Quarantaine manuelle");
                match security::quarantine(state, g, user.id.get(), reason).await {
                    Ok(()) => {
                        let _ = state.db.add_sanction(g as i64, user.id.get() as i64, cmd.user.id.get() as i64, "quarantine", reason, None, "command").await;
                        followup(ctx, cmd, format!("✅ **{}** est en quarantaine.", user.name)).await
                    }
                    Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
                }
            } else {
                match security::release(state, g, user.id.get(), Some(cmd.user.id.get())).await {
                    Ok(()) => followup(ctx, cmd, format!("✅ **{}** a été libéré.", user.name)).await,
                    Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
                }
            }
        }
        "ticket" => {
            let Some((name, o)) = sub(&options) else { return };
            match name {
                "open" => {
                    defer(ctx, cmd).await;
                    match tickets::open(state, guild, &cmd.user).await {
                        Ok(ch) => followup(ctx, cmd, format!("✅ Ticket créé : <#{ch}>")).await,
                        Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
                    }
                }
                "close" => {
                    let Ok(Some(t)) = state.db.ticket_by_channel(cmd.channel_id.get() as i64).await else {
                        return respond(ctx, cmd, "❌ Ce salon n'est pas un ticket ouvert.", true).await;
                    };
                    let cfg = state.config(g).await;
                    let roles: Vec<RoleId> = cmd.member.as_ref().map(|m| m.roles.clone()).unwrap_or_default();
                    let staff = has_permission(state, cmd, Permissions::MANAGE_CHANNELS).await || roles.iter().any(|r| cfg.tickets.support_roles.iter().any(|s| s.0 == r.get()));
                    if !staff && t.user_id as u64 != cmd.user.id.get() {
                        return respond(ctx, cmd, "❌ Vous ne pouvez pas fermer ce ticket.", true).await;
                    }
                    respond(ctx, cmd, "🔒 Fermeture du ticket…", true).await;
                    if let Err(e) = tickets::close(state, g, t.id, cmd.user.id.get()).await {
                        let _ = cmd.channel_id.say(&ctx.http, format!("❌ {e}")).await;
                    }
                }
                "panel" => {
                    if !has_permission(state, cmd, Permissions::MANAGE_GUILD).await {
                        return respond(ctx, cmd, "❌ Permission insuffisante.", true).await;
                    }
                    let ch = get_channel(o, "salon").unwrap_or(cmd.channel_id);
                    match tickets::send_panel(state, g, ch.get()).await {
                        Ok(()) => respond(ctx, cmd, format!("✅ Panneau envoyé dans <#{ch}>."), true).await,
                        Err(e) => respond(ctx, cmd, format!("❌ {e}"), true).await,
                    }
                }
                _ => {}
            }
        }
        "suggest" => {
            let text = get_str(&options, "suggestion").unwrap_or("");
            defer(ctx, cmd).await;
            match suggestions::create(state, g, &cmd.user, text).await {
                Ok(row) => followup(ctx, cmd, format!("✅ Suggestion #{} publiée dans <#{}>.", row.id, row.channel_id as u64)).await,
                Err(e) => followup(ctx, cmd, format!("❌ {e}")).await,
            }
        }
        "rank" => {
            let cfg = state.config(g).await;
            if !cfg.levels.enabled {
                return respond(ctx, cmd, "Le système de niveaux est désactivé.", true).await;
            }
            let user = get_user(&options, "membre").unwrap_or(&cmd.user);
            let row = state.db.get_level(g as i64, user.id.get() as i64).await.ok().flatten();
            let (xp, level, messages) = row.map(|r| (r.xp, r.level, r.messages)).unwrap_or((0, 0, 0));
            let (_, into) = levels::level_from_xp(xp);
            let need = levels::xp_for_next(level);
            let rank = state.db.rank_of(g as i64, xp).await.unwrap_or(0);
            let filled = ((into as f64 / need as f64) * 20.0).round() as usize;
            let bar = format!("{}{}", "▰".repeat(filled.min(20)), "▱".repeat(20 - filled.min(20)));
            let embed = CreateEmbed::new()
                .author(CreateEmbedAuthor::new(&user.name).icon_url(user.face()))
                .title(format!("Niveau {level}"))
                .description(format!("{bar}\n**{into} / {need} XP**"))
                .field("Rang", format!("#{rank}"), true)
                .field("XP totale", xp.to_string(), true)
                .field("Messages", messages.to_string(), true)
                .color(0x8B5CF6);
            respond_embed(ctx, cmd, embed, false).await
        }
        "leaderboard" => {
            let rows = state.db.leaderboard(g as i64, 10, 0).await.unwrap_or_default();
            let medals = ["🥇", "🥈", "🥉"];
            let body = if rows.is_empty() {
                "Personne n'a encore gagné d'XP.".to_string()
            } else {
                rows.iter()
                    .enumerate()
                    .map(|(i, r)| format!("{} <@{}> — niveau **{}** ({} XP)", medals.get(i).map(|m| m.to_string()).unwrap_or(format!("`#{}`", i + 1)), r.user_id as u64, r.level, r.xp))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            respond_embed(ctx, cmd, CreateEmbed::new().title("🏆 Classement").description(body).color(0x8B5CF6), false).await
        }
        "dashboard" => {
            let url = format!("{}/guild/{g}/overview", state.settings.frontend_url.trim_end_matches('/'));
            respond(ctx, cmd, format!("🖥️ Panel du Cartel : {url}"), true).await
        }
        "help" => {
            let embed = CreateEmbed::new()
                .title("Le Cartel — Commandes")
                .color(0x8B5CF6)
                .field("🔨 Modération", "`/ban` `/unban` `/kick` `/timeout` `/untimeout` `/warn` `/warnings` `/clear` `/purge` `/slowmode` `/lock` `/unlock` `/nick`", false)
                .field("🛡️ Sécurité", "`/lockdown on|off` `/quarantine add|release`", false)
                .field("🎉 Giveaways", "`/giveaway start|end|reroll|list|verify`", false)
                .field("🎫 Communauté", "`/ticket open|close|panel` `/suggest` `/rank` `/leaderboard`", false)
                .field("🖥️ Panel", "`/dashboard` — toute la configuration se fait depuis le panel web.", false);
            respond_embed(ctx, cmd, embed, true).await
        }
        _ => respond(ctx, cmd, "Commande inconnue.", true).await,
    }
}
