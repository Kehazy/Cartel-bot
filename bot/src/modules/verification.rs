//! Processus d'accueil : les nouveaux membres valident le règlement via un bouton
//! pour recevoir le rôle « vérifié ». Optionnellement, @everyone ne voit plus les salons.

use serenity::all::*;
use serde_json::json;

use super::logs::{log, LogEntry};
use crate::template::render;
use crate::util::{bot_id, cid, rid, vars_for};
use crate::BotState;
use nexus_core::guild_config::parse_color;
use nexus_core::LogCategory;

pub const BUTTON_ID: &str = "verify:accept";

/// Publie (ou republie) le panneau de vérification dans le salon configuré.
pub async fn send_panel(state: &BotState, guild: u64) -> Result<MessageId, String> {
    let cfg = state.config(guild).await;
    let v = &cfg.verification;
    let channel = v.channel.ok_or("Aucun salon de vérification configuré")?;
    if v.role.is_none() {
        return Err("Aucun rôle « vérifié » configuré".into());
    }
    let d = state.d();
    let me = d.http.get_current_user().await.map_err(|e| e.to_string())?;
    let vars = vars_for(d, GuildId::new(guild), &me);
    let embed = CreateEmbed::new()
        .title(render(&v.title, &vars))
        .description(render(&v.description.replace("\\n", "\n"), &vars))
        .color(parse_color(&v.color));
    let button = CreateButton::new(BUTTON_ID).label(v.button_label.clone()).style(ButtonStyle::Success).emoji('✅');
    let msg = cid(channel.0)
        .send_message(d, CreateMessage::new().embed(embed).components(vec![CreateActionRow::Buttons(vec![button])]))
        .await
        .map_err(|e| format!("Envoi impossible dans <#{}> : {e}", channel.0))?;
    Ok(msg.id)
}

/// Clic sur « J'accepte le règlement ».
pub async fn on_button(state: &BotState, comp: &ComponentInteraction) -> String {
    let Some(guild) = comp.guild_id else { return "Indisponible en message privé.".into() };
    let cfg = state.config(guild.get()).await;
    let v = &cfg.verification;
    if !v.enabled {
        return "La vérification est désactivée sur ce serveur.".into();
    }
    let Some(role) = v.role else { return "Aucun rôle de vérification configuré : prévenez un administrateur.".into() };
    let Some(member) = comp.member.as_ref() else { return "Membre introuvable.".into() };
    if member.roles.iter().any(|r| r.get() == role.0) {
        return "✅ Vous êtes déjà vérifié.".into();
    }
    if let Some(q) = cfg.security.quarantine_role {
        if member.roles.iter().any(|r| r.get() == q.0) {
            return "🔒 Votre compte est en quarantaine : un administrateur doit d'abord vérifier votre situation.".into();
        }
    }
    let age_days = (nexus_core::now() - member.user.id.created_at().unix_timestamp()) / 86_400;
    if v.min_account_age_days > 0 && age_days < v.min_account_age_days as i64 {
        log(
            state,
            LogEntry::new(guild.get(), LogCategory::Members, "verification_refused", format!("{} : compte trop récent pour la vérification", member.user.name))
                .user(member.user.id.get())
                .details(json!({ "âge_jours": age_days, "minimum": v.min_account_age_days })),
        )
        .await;
        return format!("⏳ Votre compte doit avoir au moins {} jour(s) pour accéder au serveur. Réessayez plus tard.", v.min_account_age_days);
    }
    let d = state.d();
    if let Err(e) = d.http.add_member_role(guild, member.user.id, rid(role.0), Some("Vérification : règlement accepté")).await {
        super::logs::error(state, guild.get(), "vérification", format!("attribution du rôle impossible (le rôle du bot doit être au-dessus) : {e}")).await;
        return "❌ Impossible de vous attribuer le rôle : prévenez un administrateur.".into();
    }
    log(state, LogEntry::new(guild.get(), LogCategory::Members, "verified", format!("{} a validé le règlement", member.user.name)).user(member.user.id.get())).await;
    "✅ Bienvenue ! Vous avez maintenant accès au serveur.".into()
}

/// Résultat d'une configuration automatique : étapes réalisées, lisibles par l'utilisateur.
pub type Steps = Vec<String>;

/// Crée le rôle et le salon de vérification s'ils n'existent pas, applique la restriction
/// optionnelle de @everyone, enregistre la configuration et publie le panneau.
pub async fn setup(state: &BotState, guild: u64, by: u64, restrict: bool) -> Result<Steps, String> {
    let d = state.d();
    let g = GuildId::new(guild);
    let mut cfg = (*state.config(guild).await).clone();
    let mut steps = Steps::new();
    let reason = "Le Cartel : configuration de la vérification";

    let (role_exists, channel_exists, everyone_perms) = {
        let guild_ref = d.cache.guild(g).ok_or("Serveur absent du cache, réessayez dans quelques secondes")?;
        (
            cfg.verification.role.map(|r| guild_ref.roles.contains_key(&rid(r.0))).unwrap_or(false),
            cfg.verification.channel.map(|c| guild_ref.channels.contains_key(&cid(c.0))).unwrap_or(false),
            guild_ref.roles.get(&RoleId::new(guild)).map(|r| r.permissions).unwrap_or_default(),
        )
    };

    // 1. Rôle « vérifié »
    let role = if role_exists {
        rid(cfg.verification.role.unwrap().0)
    } else {
        let r = g
            .create_role(d, EditRole::new().name("✅ Vérifié").colour(0x10b981).permissions(Permissions::empty()).audit_log_reason(reason))
            .await
            .map_err(|e| format!("Création du rôle impossible : {e}"))?;
        steps.push("Rôle « ✅ Vérifié » créé".into());
        r.id
    };
    cfg.verification.role = Some(nexus_core::Sf(role.get()));

    // 2. Salon de vérification : visible par tous, écriture réservée au bot.
    let channel = if channel_exists {
        cid(cfg.verification.channel.unwrap().0)
    } else {
        let overwrites = vec![
            PermissionOverwrite {
                allow: Permissions::VIEW_CHANNEL | Permissions::READ_MESSAGE_HISTORY,
                deny: Permissions::SEND_MESSAGES | Permissions::ADD_REACTIONS | Permissions::CREATE_PUBLIC_THREADS | Permissions::CREATE_PRIVATE_THREADS,
                kind: PermissionOverwriteType::Role(RoleId::new(guild)),
            },
            // Les membres déjà vérifiés n'ont plus besoin de voir ce salon.
            PermissionOverwrite { allow: Permissions::empty(), deny: Permissions::VIEW_CHANNEL, kind: PermissionOverwriteType::Role(role) },
            PermissionOverwrite {
                allow: Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES | Permissions::EMBED_LINKS | Permissions::READ_MESSAGE_HISTORY,
                deny: Permissions::empty(),
                kind: PermissionOverwriteType::Member(bot_id(d)),
            },
        ];
        let c = g
            .create_channel(d, CreateChannel::new("✅・vérification").kind(ChannelType::Text).topic("Validez le règlement pour accéder au serveur.").position(0).permissions(overwrites).audit_log_reason(reason))
            .await
            .map_err(|e| format!("Création du salon impossible : {e}"))?;
        steps.push("Salon « ✅・vérification » créé".into());
        c.id
    };
    cfg.verification.channel = Some(nexus_core::Sf(channel.get()));
    cfg.verification.enabled = true;

    // 3. Restriction : @everyone perd « Voir les salons », le rôle vérifié l'obtient.
    if restrict {
        g.edit_role(d, role, EditRole::new().permissions(Permissions::VIEW_CHANNEL).audit_log_reason(reason))
            .await
            .map_err(|e| format!("Mise à jour du rôle vérifié impossible : {e}"))?;
        if everyone_perms.contains(Permissions::VIEW_CHANNEL) {
            g.edit_role(d, RoleId::new(guild), EditRole::new().permissions(everyone_perms - Permissions::VIEW_CHANNEL).audit_log_reason(reason))
                .await
                .map_err(|e| format!("Modification de @everyone impossible : {e}"))?;
        }
        cfg.verification.restrict_unverified = true;
        steps.push("Les membres non vérifiés ne voient plus que le salon de vérification (les salons ayant une autorisation explicite pour @everyone restent visibles)".into());
    }

    state.save_config(guild, cfg, Some(by)).await.map_err(|e| e.to_string())?;
    send_panel(state, guild).await?;
    steps.push(format!("Panneau publié dans <#{}>", channel.get()));
    log(state, LogEntry::new(guild, LogCategory::Server, "verification_setup", "Processus de vérification configuré").actor(by).details(json!({ "étapes": steps.join(" · ") }))).await;
    Ok(steps)
}

/// Annule la restriction : @everyone retrouve « Voir les salons ».
pub async fn lift_restriction(state: &BotState, guild: u64, by: u64) -> Result<(), String> {
    let d = state.d();
    let g = GuildId::new(guild);
    let perms = d.cache.guild(g).and_then(|gg| gg.roles.get(&RoleId::new(guild)).map(|r| r.permissions)).unwrap_or_default();
    g.edit_role(d, RoleId::new(guild), EditRole::new().permissions(perms | Permissions::VIEW_CHANNEL).audit_log_reason("Le Cartel : fin de la restriction des non-vérifiés"))
        .await
        .map_err(|e| format!("Modification de @everyone impossible : {e}"))?;
    let mut cfg = (*state.config(guild).await).clone();
    cfg.verification.restrict_unverified = false;
    state.save_config(guild, cfg, Some(by)).await.map_err(|e| e.to_string())?;
    log(state, LogEntry::new(guild, LogCategory::Server, "verification_unrestricted", "Les salons sont de nouveau visibles par @everyone").actor(by)).await;
    Ok(())
}
