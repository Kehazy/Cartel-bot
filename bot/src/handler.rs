//! Gestionnaire d'évènements Discord : route chaque évènement vers les modules.

use nexus_core::LogCategory;
use nexus_db::StatField;
use serde_json::json;
use serenity::all::*;
use serenity::async_trait;
use std::sync::Arc;

use crate::modules::logs::{log, LogEntry};
use crate::modules::security::JoinVerdict;
use crate::modules::{automod, autoresponder, giveaways, honeypot, levels, notifications, scheduler, security, stats, suggestions, tickets};
use crate::BotState;

pub struct Handler {
    pub state: Arc<BotState>,
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        tracing::info!("connecté en tant que {} ({} serveurs)", ready.user.name, ready.guilds.len());
        ctx.set_activity(Some(ActivityData::watching("vos serveurs • /help")));
        crate::commands::register(&self.state, &ctx.http).await;
        scheduler::start(self.state.clone());
    }

    async fn guild_create(&self, _ctx: Context, guild: Guild, _is_new: Option<bool>) {
        let _ = self.state.db.upsert_guild(guild.id.get() as i64, &guild.name, guild.icon.map(|i| i.to_string()).as_deref(), guild.member_count as i64).await;
    }

    async fn guild_delete(&self, _ctx: Context, incomplete: UnavailableGuild, _full: Option<Guild>) {
        if !incomplete.unavailable {
            let _ = self.state.db.set_guild_inactive(incomplete.id.get() as i64).await;
        }
    }

    async fn message(&self, _ctx: Context, msg: Message) {
        let Some(guild) = msg.guild_id else { return };
        let state = &self.state;
        let g = guild.get();

        // Boosts signalés par message système.
        if matches!(msg.kind, MessageType::NitroBoost | MessageType::NitroTier1 | MessageType::NitroTier2 | MessageType::NitroTier3) {
            notifications::boost(state, guild, &msg.author).await;
            return;
        }
        if msg.author.id == crate::util::bot_id(state.d()) {
            return;
        }
        let cfg = state.config(g).await;
        if !msg.author.bot {
            stats::count_message(state, g);
        }
        if honeypot::on_message(state, &msg).await {
            return;
        }
        if security::on_message(state, &msg, &cfg).await {
            return;
        }
        if msg.author.bot || msg.webhook_id.is_some() {
            return;
        }
        if automod::on_message(state, &msg, &cfg).await {
            return;
        }
        tokio::join!(levels::on_message(state, &msg, &cfg), autoresponder::on_message(state, &msg, &cfg));
    }

    async fn reaction_add(&self, _ctx: Context, reaction: Reaction) {
        honeypot::on_reaction(&self.state, &reaction).await;
    }

    async fn guild_member_addition(&self, _ctx: Context, member: Member) {
        let state = &self.state;
        let g = member.guild_id.get();
        let cfg = state.config(g).await;
        state.counter_dirty.insert(g);
        // La protection passe en premier : en cas de raid, chaque milliseconde compte.
        let verdict = security::on_member_join(state, &member, &cfg).await;
        let age_days = (nexus_core::now() - member.user.id.created_at().unix_timestamp()) / 86_400;
        let journal = async {
            stats::incr(state, g, StatField::Joins).await;
            log(
                state,
                LogEntry::new(g, LogCategory::Members, "join", format!("{} a rejoint le serveur", member.user.name))
                    .user(member.user.id.get())
                    .details(json!({ "compte_créé": format!("<t:{}:R>", member.user.id.created_at().unix_timestamp()), "âge_jours": age_days, "bot": member.user.bot })),
            )
            .await;
        };
        if let JoinVerdict::Handled = verdict {
            journal.await;
            return;
        }
        // Journal et message de bienvenue en parallèle.
        tokio::join!(journal, notifications::welcome(state, &member, &cfg));
    }

    async fn guild_member_removal(&self, _ctx: Context, guild_id: GuildId, user: User, _member: Option<Member>) {
        let state = &self.state;
        let g = guild_id.get();
        let cfg = state.config(g).await;
        stats::incr(state, g, StatField::Leaves).await;
        state.counter_dirty.insert(g);
        log(state, LogEntry::new(g, LogCategory::Members, "leave", format!("{} a quitté le serveur", user.name)).user(user.id.get())).await;
        notifications::goodbye(state, guild_id, &user, &cfg).await;
    }

    async fn guild_member_update(&self, _ctx: Context, old: Option<Member>, _new: Option<Member>, event: GuildMemberUpdateEvent) {
        notifications::member_update(&self.state, old.as_ref(), &event).await;
    }

    async fn guild_audit_log_entry_create(&self, _ctx: Context, entry: AuditLogEntry, guild_id: GuildId) {
        security::on_audit_entry(&self.state, guild_id, &entry).await;
    }

    async fn guild_ban_addition(&self, _ctx: Context, guild_id: GuildId, user: User) {
        log(&self.state, LogEntry::new(guild_id.get(), LogCategory::Moderation, "ban_event", format!("{} a été banni", user.name)).user(user.id.get())).await;
    }

    async fn guild_ban_removal(&self, _ctx: Context, guild_id: GuildId, user: User) {
        log(&self.state, LogEntry::new(guild_id.get(), LogCategory::Moderation, "unban_event", format!("{} a été débanni", user.name)).user(user.id.get())).await;
    }

    async fn channel_create(&self, _ctx: Context, channel: GuildChannel) {
        log(&self.state, LogEntry::new(channel.guild_id.get(), LogCategory::Server, "channel_create", format!("Salon créé : #{} ({:?})", channel.name, channel.kind))).await;
    }

    async fn channel_delete(&self, _ctx: Context, channel: GuildChannel, _messages: Option<Vec<Message>>) {
        let _ = self.state.db.ticket_by_channel(channel.id.get() as i64).await;
        log(&self.state, LogEntry::new(channel.guild_id.get(), LogCategory::Server, "channel_delete", format!("Salon supprimé : #{}", channel.name))).await;
    }

    async fn guild_role_create(&self, _ctx: Context, role: Role) {
        log(&self.state, LogEntry::new(role.guild_id.get(), LogCategory::Server, "role_create", format!("Rôle créé : {}", role.name))).await;
    }

    async fn guild_role_delete(&self, _ctx: Context, guild_id: GuildId, role_id: RoleId, role: Option<Role>) {
        let name = role.map(|r| r.name).unwrap_or_else(|| role_id.to_string());
        log(&self.state, LogEntry::new(guild_id.get(), LogCategory::Server, "role_delete", format!("Rôle supprimé : {name}"))).await;
    }

    async fn guild_update(&self, _ctx: Context, old: Option<Guild>, new: PartialGuild) {
        let Some(old) = old else { return };
        let mut changes = serde_json::Map::new();
        if old.name != new.name {
            changes.insert("nom".into(), json!(format!("{} → {}", old.name, new.name)));
        }
        if old.icon != new.icon {
            changes.insert("icône".into(), json!("modifiée"));
        }
        if old.verification_level != new.verification_level {
            changes.insert("vérification".into(), json!(format!("{:?} → {:?}", old.verification_level, new.verification_level)));
        }
        if old.vanity_url_code != new.vanity_url_code {
            changes.insert("url_personnalisée".into(), json!(format!("{:?} → {:?}", old.vanity_url_code, new.vanity_url_code)));
        }
        if old.owner_id != new.owner_id {
            changes.insert("propriétaire".into(), json!(format!("<@{}> → <@{}>", old.owner_id, new.owner_id)));
        }
        if !changes.is_empty() {
            log(&self.state, LogEntry::new(new.id.get(), LogCategory::Server, "server_update", "Modification importante du serveur").details(serde_json::Value::Object(changes))).await;
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let state = &self.state;
        match interaction {
            Interaction::Command(cmd) => crate::commands::handle(state, &ctx, &cmd).await,
            Interaction::Component(comp) => {
                let id = comp.data.custom_id.clone();
                // Les actions longues sont différées pour respecter le délai de 3 s de Discord.
                let _ = comp.defer_ephemeral(&ctx.http).await;
                let text = if let Some(gid) = id.strip_prefix(giveaways::BUTTON_PREFIX).and_then(|s| s.parse::<i64>().ok()) {
                    giveaways::on_button(state, &comp, gid).await
                } else if id.starts_with("ticket:") {
                    tickets::on_button(state, &comp).await
                } else if id.starts_with("sugg:") {
                    suggestions::on_button(state, &comp).await
                } else if id == crate::modules::verification::BUTTON_ID {
                    crate::modules::verification::on_button(state, &comp).await
                } else {
                    "Ce bouton n'est plus actif.".to_string()
                };
                let _ = comp.edit_response(&ctx.http, EditInteractionResponse::new().content(text)).await;
            }
            _ => {}
        }
    }
}
