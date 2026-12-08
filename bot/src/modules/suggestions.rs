//! Suggestions : publication avec votes par boutons, validation/refus depuis le dashboard.

use nexus_core::LogCategory;
use nexus_db::SuggestionRow;
use serenity::all::*;

use super::logs::{log, LogEntry};
use crate::util::{cid, truncate};
use crate::BotState;

pub const UP_PREFIX: &str = "sugg:up:";
pub const DOWN_PREFIX: &str = "sugg:down:";

fn status_label(s: &str) -> (&'static str, u32) {
    match s {
        "accepted" => ("✅ Acceptée", 0x10B981),
        "rejected" => ("❌ Refusée", 0xEF4444),
        "considered" => ("🤔 À l'étude", 0xF59E0B),
        _ => ("🗳️ En attente", 0x3B82F6),
    }
}

pub fn embed(s: &SuggestionRow, author: Option<&User>) -> CreateEmbed {
    let (label, color) = status_label(&s.status);
    let mut e = CreateEmbed::new()
        .title(format!("💡 Suggestion #{}", s.id))
        .description(truncate(&s.content, 4000))
        .color(color)
        .field("Statut", label, true)
        .field("Votes", format!("👍 {} • 👎 {}", s.upvotes, s.downvotes), true);
    if let Some(note) = s.review_note.as_ref().filter(|n| !n.is_empty()) {
        e = e.field("Réponse de l'équipe", truncate(note, 1000), false);
    }
    match author {
        Some(a) => e.author(CreateEmbedAuthor::new(&a.name).icon_url(a.face())),
        None => e.footer(CreateEmbedFooter::new(format!("Proposée par l'utilisateur {}", s.user_id as u64))),
    }
}

fn buttons(s: &SuggestionRow) -> Vec<CreateActionRow> {
    let closed = s.status == "accepted" || s.status == "rejected";
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(format!("{UP_PREFIX}{}", s.id)).emoji('👍').label(s.upvotes.to_string()).style(ButtonStyle::Success).disabled(closed),
        CreateButton::new(format!("{DOWN_PREFIX}{}", s.id)).emoji('👎').label(s.downvotes.to_string()).style(ButtonStyle::Danger).disabled(closed),
    ])]
}

pub async fn create(state: &BotState, guild: u64, user: &User, content: &str) -> Result<SuggestionRow, String> {
    let cfg = state.config(guild).await;
    if !cfg.suggestions.enabled {
        return Err("Les suggestions sont désactivées sur ce serveur.".into());
    }
    let channel = cfg.suggestions.channel.ok_or("Aucun salon de suggestions configuré.")?;
    let content = content.trim();
    if content.len() < 5 || content.chars().count() > 2000 {
        return Err("La suggestion doit faire entre 5 et 2000 caractères.".into());
    }
    let row = state.db.create_suggestion(guild as i64, channel.0 as i64, user.id.get() as i64, content).await.map_err(|e| e.to_string())?;
    let msg = CreateMessage::new().embed(embed(&row, Some(user))).components(buttons(&row));
    let sent = cid(channel.0).send_message(state.d(), msg).await.map_err(|e| e.to_string())?;
    state.db.set_suggestion_message(row.id, sent.id.get() as i64).await.map_err(|e| e.to_string())?;
    log(state, LogEntry::new(guild, LogCategory::Automations, "suggestion", format!("Nouvelle suggestion #{}", row.id)).user(user.id.get())).await;
    Ok(row)
}

async fn refresh(state: &BotState, s: &SuggestionRow) {
    let Some(mid) = s.message_id else { return };
    let author = UserId::new(s.user_id as u64).to_user(state.d()).await.ok();
    let _ = cid(s.channel_id as u64)
        .edit_message(state.d(), MessageId::new(mid as u64), EditMessage::new().embed(embed(s, author.as_ref())).components(buttons(s)))
        .await;
}

pub async fn on_button(state: &BotState, comp: &ComponentInteraction) -> String {
    let id = comp.data.custom_id.as_str();
    let (vote, sid) = if let Some(s) = id.strip_prefix(UP_PREFIX) {
        (1, s)
    } else if let Some(s) = id.strip_prefix(DOWN_PREFIX) {
        (-1, s)
    } else {
        return "Action inconnue.".into();
    };
    let Ok(sid) = sid.parse::<i64>() else { return "Suggestion invalide.".into() };
    match state.db.get_suggestion(sid).await {
        Ok(Some(s)) if s.status == "accepted" || s.status == "rejected" => return "Cette suggestion est clôturée.".into(),
        Ok(Some(_)) => {}
        _ => return "Suggestion introuvable.".into(),
    }
    match state.db.vote_suggestion(sid, comp.user.id.get() as i64, vote).await {
        Ok(row) => {
            refresh(state, &row).await;
            "Vote enregistré (cliquez à nouveau pour le retirer).".into()
        }
        Err(e) => format!("Erreur : {e}"),
    }
}

pub async fn review(state: &BotState, guild: u64, id: i64, status: &str, by: u64, note: &str) -> Result<SuggestionRow, String> {
    if !["pending", "considered", "accepted", "rejected"].contains(&status) {
        return Err("Statut invalide.".into());
    }
    let row = state
        .db
        .review_suggestion(guild as i64, id, status, by as i64, &truncate(note, 1000))
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Suggestion introuvable")?;
    refresh(state, &row).await;
    log(state, LogEntry::new(guild, LogCategory::Automations, "suggestion_review", format!("Suggestion #{id} : {}", status_label(status).0)).actor(by).user(row.user_id as u64)).await;
    Ok(row)
}
