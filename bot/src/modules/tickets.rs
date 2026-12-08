//! Tickets : panneau avec bouton, salon privé par ticket, prise en charge, fermeture avec transcription.

use nexus_core::{now, LogCategory};
use nexus_db::TicketRow;
use serde_json::json;
use serenity::all::*;

use super::logs::{log, LogEntry};
use crate::template::render;
use crate::util::{cid, truncate, vars_for};
use crate::BotState;

pub const OPEN_ID: &str = "ticket:open";
pub const CLOSE_PREFIX: &str = "ticket:close:";
pub const CLAIM_PREFIX: &str = "ticket:claim:";

/// Envoie le panneau d'ouverture de tickets dans un salon.
pub async fn send_panel(state: &BotState, guild: u64, channel: u64) -> Result<(), String> {
    let cfg = state.config(guild).await;
    let t = &cfg.tickets;
    if !t.enabled {
        return Err("Le système de tickets est désactivé.".into());
    }
    let msg = CreateMessage::new()
        .embed(CreateEmbed::new().title(&t.panel_title).description(&t.panel_description).color(0x8B5CF6))
        .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(OPEN_ID).label(truncate(&t.button_label, 80)).emoji('🎫').style(ButtonStyle::Primary)])]);
    cid(channel).send_message(state.d(), msg).await.map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn open(state: &BotState, guild: GuildId, user: &User) -> Result<ChannelId, String> {
    let cfg = state.config(guild.get()).await;
    let t = &cfg.tickets;
    if !t.enabled {
        return Err("Le système de tickets est désactivé.".into());
    }
    let open = state.db.open_tickets_for(guild.get() as i64, user.id.get() as i64).await.map_err(|e| e.to_string())?;
    if open >= t.max_open_per_user as i64 {
        return Err(format!("Vous avez déjà {open} ticket(s) ouvert(s)."));
    }
    let d = state.d();
    let number = state.db.next_ticket_number(guild.get() as i64).await.map_err(|e| e.to_string())?;
    let bot = crate::util::bot_id(d);
    let view = Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES | Permissions::READ_MESSAGE_HISTORY | Permissions::ATTACH_FILES | Permissions::EMBED_LINKS;
    let mut overwrites = vec![
        PermissionOverwrite { allow: Permissions::empty(), deny: Permissions::VIEW_CHANNEL, kind: PermissionOverwriteType::Role(RoleId::new(guild.get())) },
        PermissionOverwrite { allow: view, deny: Permissions::empty(), kind: PermissionOverwriteType::Member(user.id) },
        PermissionOverwrite { allow: view | Permissions::MANAGE_CHANNELS | Permissions::MANAGE_MESSAGES, deny: Permissions::empty(), kind: PermissionOverwriteType::Member(bot) },
    ];
    for r in &t.support_roles {
        overwrites.push(PermissionOverwrite { allow: view | Permissions::MANAGE_MESSAGES, deny: Permissions::empty(), kind: PermissionOverwriteType::Role(RoleId::new(r.0)) });
    }
    let mut builder = CreateChannel::new(format!("ticket-{number:04}"))
        .kind(ChannelType::Text)
        .topic(format!("Ticket #{number} de {} ({})", user.name, user.id))
        .permissions(overwrites);
    if let Some(cat) = t.category {
        builder = builder.category(ChannelId::new(cat.0));
    }
    let channel = guild.create_channel(d, builder).await.map_err(|e| format!("Création du salon impossible : {e}"))?;
    let row = state.db.create_ticket(guild.get() as i64, number, channel.id.get() as i64, user.id.get() as i64).await.map_err(|e| e.to_string())?;

    let welcome = render(&t.welcome_message, &vars_for(d, guild, user));
    let support = t.support_roles.iter().map(|r| format!("<@&{}>", r.0)).collect::<Vec<_>>().join(" ");
    let msg = CreateMessage::new()
        .content(format!("<@{}> {support}", user.id))
        .allowed_mentions(CreateAllowedMentions::new().users(vec![user.id]).roles(t.support_roles.iter().map(|r| RoleId::new(r.0))))
        .embed(CreateEmbed::new().title(format!("🎫 Ticket #{number}")).description(welcome).color(0x8B5CF6))
        .components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(format!("{CLAIM_PREFIX}{}", row.id)).label("Prendre en charge").emoji('🙋').style(ButtonStyle::Secondary),
            CreateButton::new(format!("{CLOSE_PREFIX}{}", row.id)).label("Fermer").emoji('🔒').style(ButtonStyle::Danger),
        ])]);
    let _ = channel.id.send_message(d, msg).await;
    log(state, LogEntry::new(guild.get(), LogCategory::Automations, "ticket_open", format!("Ticket #{number} ouvert ({})", channel.id.mention())).user(user.id.get())).await;
    Ok(channel.id)
}

pub async fn claim(state: &BotState, guild: u64, ticket_id: i64, by: u64) -> Result<TicketRow, String> {
    let t = state.db.get_ticket(guild as i64, ticket_id).await.map_err(|e| e.to_string())?.ok_or("Ticket introuvable")?;
    if t.status != "open" {
        return Err("Ce ticket est fermé.".into());
    }
    state.db.claim_ticket(ticket_id, by as i64).await.map_err(|e| e.to_string())?;
    let _ = cid(t.channel_id as u64)
        .send_message(state.d(), CreateMessage::new().content(format!("🙋 Ticket pris en charge par <@{by}>.")).allowed_mentions(CreateAllowedMentions::new()))
        .await;
    Ok(t)
}

/// Ferme un ticket : génère la transcription, l'enregistre, l'envoie au salon de logs puis supprime le salon.
pub async fn close(state: &BotState, guild: u64, ticket_id: i64, by: u64) -> Result<(), String> {
    let t = state.db.get_ticket(guild as i64, ticket_id).await.map_err(|e| e.to_string())?.ok_or("Ticket introuvable")?;
    if t.status != "open" {
        return Err("Ce ticket est déjà fermé.".into());
    }
    let d = state.d();
    let channel = cid(t.channel_id as u64);
    let transcript = build_transcript(state, channel).await;
    if !state.db.close_ticket(ticket_id, by as i64, &transcript).await.map_err(|e| e.to_string())? {
        return Err("Ce ticket est déjà fermé.".into());
    }
    let cfg = state.config(guild).await;
    if let Some(log_ch) = cfg.tickets.log_channel {
        let file = CreateAttachment::bytes(transcript.clone().into_bytes(), format!("ticket-{:04}.txt", t.number));
        let _ = cid(log_ch.0)
            .send_message(
                d,
                CreateMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title(format!("🔒 Ticket #{} fermé", t.number))
                            .description(format!("Ouvert par <@{}> • Fermé par <@{by}>\nOuvert <t:{}:R>", t.user_id as u64, t.created_at))
                            .color(0x64748B),
                    )
                    .add_file(file),
            )
            .await;
    }
    let _ = channel.say(d, "🔒 Ticket fermé. Ce salon sera supprimé dans 5 secondes.").await;
    let http = d.http.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        let _ = channel.delete(&http).await;
    });
    log(state, LogEntry::new(guild, LogCategory::Automations, "ticket_close", format!("Ticket #{} fermé", t.number)).user(t.user_id as u64).actor(by).details(json!({ "durée": nexus_core::format_duration((now() - t.created_at).max(0) as u64) }))).await;
    Ok(())
}

async fn build_transcript(state: &BotState, channel: ChannelId) -> String {
    let d = state.d();
    let mut all: Vec<Message> = Vec::new();
    let mut before: Option<MessageId> = None;
    for _ in 0..10 {
        let mut b = GetMessages::new().limit(100);
        if let Some(bf) = before {
            b = b.before(bf);
        }
        let Ok(batch) = channel.messages(d, b).await else { break };
        if batch.is_empty() {
            break;
        }
        before = batch.last().map(|m| m.id);
        all.extend(batch);
    }
    all.reverse();
    let mut out = String::new();
    for m in all {
        let ts = chrono::DateTime::from_timestamp(m.timestamp.unix_timestamp(), 0).map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
        out.push_str(&format!("[{ts}] {} ({}) : {}", m.author.name, m.author.id, m.content));
        for a in &m.attachments {
            out.push_str(&format!(" [pièce jointe : {}]", a.url));
        }
        for e in &m.embeds {
            if let Some(t) = &e.title {
                out.push_str(&format!(" [embed : {t}]"));
            }
        }
        out.push('\n');
    }
    out
}

/// Bouton de ticket : ouvrir / prendre en charge / fermer.
pub async fn on_button(state: &BotState, comp: &ComponentInteraction) -> String {
    let Some(guild) = comp.guild_id else { return "Action impossible en message privé.".into() };
    let id = comp.data.custom_id.as_str();
    if id == OPEN_ID {
        return match open(state, guild, &comp.user).await {
            Ok(ch) => format!("✅ Ticket créé : {}", ch.mention()),
            Err(e) => format!("❌ {e}"),
        };
    }
    let cfg = state.config(guild.get()).await;
    let roles: Vec<RoleId> = comp.member.as_ref().map(|m| m.roles.clone()).unwrap_or_default();
    let perms = comp.member.as_ref().and_then(|m| m.permissions).unwrap_or_else(Permissions::empty);
    let is_staff = perms.contains(Permissions::MANAGE_CHANNELS) || roles.iter().any(|r| cfg.tickets.support_roles.iter().any(|s| s.0 == r.get()));
    if let Some(tid) = id.strip_prefix(CLAIM_PREFIX).and_then(|s| s.parse::<i64>().ok()) {
        if !is_staff {
            return "❌ Seule l'équipe de support peut prendre en charge un ticket.".into();
        }
        return match claim(state, guild.get(), tid, comp.user.id.get()).await {
            Ok(_) => "✅ Ticket pris en charge.".into(),
            Err(e) => format!("❌ {e}"),
        };
    }
    if let Some(tid) = id.strip_prefix(CLOSE_PREFIX).and_then(|s| s.parse::<i64>().ok()) {
        let owner = state.db.get_ticket(guild.get() as i64, tid).await.ok().flatten().map(|t| t.user_id as u64 == comp.user.id.get()).unwrap_or(false);
        if !is_staff && !owner {
            return "❌ Vous ne pouvez pas fermer ce ticket.".into();
        }
        return match close(state, guild.get(), tid, comp.user.id.get()).await {
            Ok(()) => "🔒 Fermeture du ticket…".into(),
            Err(e) => format!("❌ {e}"),
        };
    }
    "Action inconnue.".into()
}
