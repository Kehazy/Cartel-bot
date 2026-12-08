//! Commandes slash : enregistrement, dispatch, vérification des permissions.

mod community;
mod moderation;

use serenity::all::*;

use crate::BotState;

fn opt(kind: CommandOptionType, name: &str, desc: &str, required: bool) -> CreateCommandOption {
    CreateCommandOption::new(kind, name, desc).required(required)
}

fn user_opt(required: bool) -> CreateCommandOption {
    opt(CommandOptionType::User, "membre", "Membre ciblé", required)
}

fn reason_opt() -> CreateCommandOption {
    opt(CommandOptionType::String, "raison", "Raison", false).max_length(500)
}

pub fn definitions() -> Vec<CreateCommand> {
    let p = |perm: Permissions| perm;
    vec![
        CreateCommand::new("ban")
            .description("Bannir un membre")
            .default_member_permissions(p(Permissions::BAN_MEMBERS))
            .add_option(user_opt(true))
            .add_option(reason_opt())
            .add_option(opt(CommandOptionType::Integer, "supprimer_jours", "Supprimer ses messages des N derniers jours (0-7)", false).min_int_value(0).max_int_value(7)),
        CreateCommand::new("unban")
            .description("Débannir un utilisateur")
            .default_member_permissions(Permissions::BAN_MEMBERS)
            .add_option(opt(CommandOptionType::String, "utilisateur_id", "ID de l'utilisateur", true).max_length(20))
            .add_option(reason_opt()),
        CreateCommand::new("kick").description("Expulser un membre").default_member_permissions(Permissions::KICK_MEMBERS).add_option(user_opt(true)).add_option(reason_opt()),
        CreateCommand::new("timeout")
            .description("Exclure temporairement un membre")
            .default_member_permissions(Permissions::MODERATE_MEMBERS)
            .add_option(user_opt(true))
            .add_option(opt(CommandOptionType::String, "duree", "Durée (ex : 10m, 2h, 1d — max 28d)", true).max_length(20))
            .add_option(reason_opt()),
        CreateCommand::new("untimeout").description("Lever une exclusion temporaire").default_member_permissions(Permissions::MODERATE_MEMBERS).add_option(user_opt(true)).add_option(reason_opt()),
        CreateCommand::new("warn").description("Avertir un membre").default_member_permissions(Permissions::MODERATE_MEMBERS).add_option(user_opt(true)).add_option(opt(CommandOptionType::String, "raison", "Raison", true).max_length(500)),
        CreateCommand::new("warnings").description("Historique des sanctions d'un membre").default_member_permissions(Permissions::MODERATE_MEMBERS).add_option(user_opt(true)),
        CreateCommand::new("clear")
            .description("Supprimer les derniers messages du salon")
            .default_member_permissions(Permissions::MANAGE_MESSAGES)
            .add_option(opt(CommandOptionType::Integer, "nombre", "Nombre de messages (1-100)", true).min_int_value(1).max_int_value(100)),
        CreateCommand::new("purge")
            .description("Suppression filtrée de messages")
            .default_member_permissions(Permissions::MANAGE_MESSAGES)
            .add_option(opt(CommandOptionType::Integer, "nombre", "Nombre max de messages (1-100)", true).min_int_value(1).max_int_value(100))
            .add_option(opt(CommandOptionType::User, "membre", "Uniquement les messages de ce membre", false))
            .add_option(opt(CommandOptionType::Boolean, "bots", "Uniquement les messages de bots", false))
            .add_option(opt(CommandOptionType::String, "contient", "Uniquement les messages contenant ce texte", false).max_length(100))
            .add_option(opt(CommandOptionType::Boolean, "liens", "Uniquement les messages avec liens", false)),
        CreateCommand::new("slowmode")
            .description("Définir le mode lent d'un salon")
            .default_member_permissions(Permissions::MANAGE_CHANNELS)
            .add_option(opt(CommandOptionType::Integer, "secondes", "Délai entre deux messages (0 = désactivé, max 21600)", true).min_int_value(0).max_int_value(21600))
            .add_option(opt(CommandOptionType::Channel, "salon", "Salon (par défaut : actuel)", false).channel_types(vec![ChannelType::Text])),
        CreateCommand::new("lock")
            .description("Verrouiller un salon")
            .default_member_permissions(Permissions::MANAGE_CHANNELS)
            .add_option(opt(CommandOptionType::Channel, "salon", "Salon (par défaut : actuel)", false).channel_types(vec![ChannelType::Text]))
            .add_option(reason_opt()),
        CreateCommand::new("unlock")
            .description("Déverrouiller un salon")
            .default_member_permissions(Permissions::MANAGE_CHANNELS)
            .add_option(opt(CommandOptionType::Channel, "salon", "Salon (par défaut : actuel)", false).channel_types(vec![ChannelType::Text])),
        CreateCommand::new("nick")
            .description("Changer le pseudo d'un membre")
            .default_member_permissions(Permissions::MANAGE_NICKNAMES)
            .add_option(user_opt(true))
            .add_option(opt(CommandOptionType::String, "pseudo", "Nouveau pseudo (vide = réinitialiser)", false).max_length(32)),
        CreateCommand::new("giveaway")
            .description("Gérer les giveaways")
            .default_member_permissions(Permissions::MANAGE_GUILD)
            .add_option(
                opt(CommandOptionType::SubCommand, "start", "Lancer un giveaway", false)
                    .add_sub_option(opt(CommandOptionType::String, "duree", "Durée (ex : 30m, 2h, 3d)", true).max_length(20))
                    .add_sub_option(opt(CommandOptionType::Integer, "gagnants", "Nombre de gagnants (1-50)", true).min_int_value(1).max_int_value(50))
                    .add_sub_option(opt(CommandOptionType::String, "recompense", "Récompense", true).max_length(200))
                    .add_sub_option(opt(CommandOptionType::Channel, "salon", "Salon (par défaut : actuel)", false).channel_types(vec![ChannelType::Text, ChannelType::News]))
                    .add_sub_option(opt(CommandOptionType::String, "description", "Description", false).max_length(1500))
                    .add_sub_option(opt(CommandOptionType::Role, "role_requis", "Rôle requis pour participer", false))
                    .add_sub_option(opt(CommandOptionType::Integer, "age_compte_min", "Âge minimum du compte (jours)", false).min_int_value(0).max_int_value(3650))
                    .add_sub_option(opt(CommandOptionType::Integer, "niveau_min", "Niveau minimum", false).min_int_value(0).max_int_value(1000)),
            )
            .add_option(opt(CommandOptionType::SubCommand, "end", "Terminer immédiatement un giveaway", false).add_sub_option(opt(CommandOptionType::Integer, "id", "ID du giveaway", true)))
            .add_option(
                opt(CommandOptionType::SubCommand, "reroll", "Relancer le tirage", false)
                    .add_sub_option(opt(CommandOptionType::Integer, "id", "ID du giveaway", true))
                    .add_sub_option(opt(CommandOptionType::Integer, "gagnants", "Nombre de nouveaux gagnants", false).min_int_value(1).max_int_value(50)),
            )
            .add_option(opt(CommandOptionType::SubCommand, "list", "Giveaways récents", false))
            .add_option(opt(CommandOptionType::SubCommand, "verify", "Vérifier l'équité d'un tirage", false).add_sub_option(opt(CommandOptionType::Integer, "id", "ID du giveaway", true))),
        CreateCommand::new("lockdown")
            .description("Mode lockdown du serveur")
            .default_member_permissions(Permissions::ADMINISTRATOR)
            .add_option(
                opt(CommandOptionType::SubCommand, "on", "Activer le lockdown", false)
                    .add_sub_option(opt(CommandOptionType::Integer, "minutes", "Durée (0 = jusqu'à levée manuelle)", false).min_int_value(0).max_int_value(10080))
                    .add_sub_option(reason_opt()),
            )
            .add_option(opt(CommandOptionType::SubCommand, "off", "Lever le lockdown", false)),
        CreateCommand::new("quarantine")
            .description("Quarantaine de sécurité")
            .default_member_permissions(Permissions::MODERATE_MEMBERS)
            .add_option(opt(CommandOptionType::SubCommand, "add", "Mettre un membre en quarantaine", false).add_sub_option(user_opt(true)).add_sub_option(reason_opt()))
            .add_option(opt(CommandOptionType::SubCommand, "release", "Libérer un membre", false).add_sub_option(user_opt(true))),
        CreateCommand::new("ticket")
            .description("Tickets de support")
            .add_option(opt(CommandOptionType::SubCommand, "open", "Ouvrir un ticket", false))
            .add_option(opt(CommandOptionType::SubCommand, "close", "Fermer le ticket actuel", false))
            .add_option(
                opt(CommandOptionType::SubCommand, "panel", "Envoyer le panneau de tickets (admin)", false)
                    .add_sub_option(opt(CommandOptionType::Channel, "salon", "Salon", false).channel_types(vec![ChannelType::Text])),
            ),
        CreateCommand::new("suggest").description("Proposer une suggestion").add_option(opt(CommandOptionType::String, "suggestion", "Votre idée", true).min_length(5).max_length(2000)),
        CreateCommand::new("rank").description("Afficher votre niveau").add_option(opt(CommandOptionType::User, "membre", "Membre", false)),
        CreateCommand::new("leaderboard").description("Classement des niveaux"),
        CreateCommand::new("dashboard").description("Lien vers le panel web"),
        CreateCommand::new("help").description("Liste des commandes du Cartel"),
    ]
    .into_iter()
    // Réservé aux administrateurs (et au créateur, qui a toutes les permissions) :
    // les autres membres ne voient même pas les commandes.
    .map(|c| c.default_member_permissions(Permissions::ADMINISTRATOR))
    .collect()
}

/// Enregistre les commandes (sur un serveur de dev si DEV_GUILD_ID est défini, sinon globalement).
pub async fn register(state: &BotState, http: &Http) {
    let defs = definitions();
    let res = match state.settings.register_commands_guild {
        Some(g) => GuildId::new(g).set_commands(http, defs).await.map(|c| c.len()),
        None => Command::set_global_commands(http, defs).await.map(|c| c.len()),
    };
    match res {
        Ok(n) => tracing::info!("{n} commandes slash enregistrées"),
        Err(e) => tracing::error!("enregistrement des commandes : {e}"),
    }
}

// ------------------------------------------------------------------ helpers de réponse

pub(crate) async fn respond(ctx: &Context, cmd: &CommandInteraction, content: impl Into<String>, ephemeral: bool) {
    let r = CreateInteractionResponse::Message(CreateInteractionResponseMessage::new().content(content).ephemeral(ephemeral).allowed_mentions(CreateAllowedMentions::new()));
    if let Err(e) = cmd.create_response(&ctx.http, r).await {
        tracing::warn!("réponse à /{} : {e}", cmd.data.name);
    }
}

pub(crate) async fn respond_embed(ctx: &Context, cmd: &CommandInteraction, embed: CreateEmbed, ephemeral: bool) {
    let r = CreateInteractionResponse::Message(CreateInteractionResponseMessage::new().embed(embed).ephemeral(ephemeral));
    if let Err(e) = cmd.create_response(&ctx.http, r).await {
        tracing::warn!("réponse à /{} : {e}", cmd.data.name);
    }
}

pub(crate) async fn defer(ctx: &Context, cmd: &CommandInteraction) {
    let _ = cmd.defer_ephemeral(&ctx.http).await;
}

pub(crate) async fn followup(ctx: &Context, cmd: &CommandInteraction, content: impl Into<String>) {
    let _ = cmd.edit_response(&ctx.http, EditInteractionResponse::new().content(content)).await;
}

/// Seuls le créateur du serveur et les administrateurs peuvent utiliser le bot.
pub(crate) fn is_admin_or_owner(state: &BotState, cmd: &CommandInteraction) -> bool {
    let Some(member) = cmd.member.as_ref() else { return false };
    if member.permissions.map(|p| p.administrator()).unwrap_or(false) {
        return true;
    }
    let Some(g) = cmd.guild_id else { return false };
    state.d().cache.guild(g).map(|guild| guild.owner_id == member.user.id).unwrap_or(false)
}

/// Vérifie la permission Discord requise (en plus de la restriction administrateur/créateur).
pub(crate) async fn has_permission(state: &BotState, cmd: &CommandInteraction, perm: Permissions) -> bool {
    is_admin_or_owner(state, cmd) || cmd.member.as_ref().and_then(|m| m.permissions).map(|p| p.contains(perm)).unwrap_or(false)
}

pub async fn handle(state: &BotState, ctx: &Context, cmd: &CommandInteraction) {
    if cmd.guild_id.is_none() {
        respond(ctx, cmd, "Les commandes du Cartel ne fonctionnent que sur un serveur.", true).await;
        return;
    }
    // Vérification côté bot : un administrateur ne peut pas ouvrir les commandes à d'autres membres
    // via les paramètres d'intégration de Discord.
    if !is_admin_or_owner(state, cmd) {
        respond(ctx, cmd, "🔒 Seuls les administrateurs et le créateur du serveur peuvent utiliser Le Cartel.", true).await;
        return;
    }
    match cmd.data.name.as_str() {
        "ban" | "unban" | "kick" | "timeout" | "untimeout" | "warn" | "warnings" | "clear" | "purge" | "slowmode" | "lock" | "unlock" | "nick" => {
            moderation::handle(state, ctx, cmd).await
        }
        _ => community::handle(state, ctx, cmd).await,
    }
}
