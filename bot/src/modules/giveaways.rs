//! Giveaways avec tirage vérifiable (commit-reveal) :
//! - à la création, une graine secrète aléatoire est générée et seule son empreinte SHA-256
//!   (« engagement ») est publiée dans l'embed ;
//! - au tirage, la graine est révélée ; les gagnants sont déterminés par
//!   `draw(graine, participants triés par ID, n)` — n'importe qui peut recalculer le résultat.

use nexus_core::{now, parse_color, LogCategory};
use nexus_db::{GiveawayRow, NewGiveaway};
use rand::RngCore;
use serde_json::json;
use serenity::all::*;
use sha2::{Digest, Sha256};

use super::logs::{log, LogEntry};
use crate::util::{cid, truncate};
use crate::BotState;

pub const BUTTON_PREFIX: &str = "gw:";

/// Tirage déterministe : à chaque tour i, h = SHA256(graine || "nexus-draw" || i en big-endian),
/// index = u64(h[0..8]) mod (participants restants). Le gagnant est retiré de la liste.
pub fn draw(seed_hex: &str, entries: &[u64], count: usize, offset: u64) -> Vec<u64> {
    let mut pool: Vec<u64> = entries.to_vec();
    pool.sort_unstable();
    pool.dedup();
    let seed = hex::decode(seed_hex).unwrap_or_default();
    let mut winners = Vec::new();
    let mut i = offset;
    while winners.len() < count && !pool.is_empty() {
        let mut h = Sha256::new();
        h.update(&seed);
        h.update(b"nexus-draw");
        h.update(i.to_be_bytes());
        let digest = h.finalize();
        let n = u64::from_be_bytes(digest[0..8].try_into().expect("8 octets"));
        let idx = (n % pool.len() as u64) as usize;
        winners.push(pool.remove(idx));
        i += 1;
    }
    winners
}

pub fn new_seed() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let seed = hex::encode(bytes);
    let commitment = hex::encode(Sha256::digest(seed.as_bytes()));
    (seed, commitment)
}

pub fn verify_commitment(seed: &str, commitment: &str) -> bool {
    hex::encode(Sha256::digest(seed.as_bytes())) == commitment
}

#[derive(Clone, Debug)]
pub struct GiveawayInput {
    pub guild: u64,
    pub channel: u64,
    pub host: u64,
    pub prize: String,
    pub description: String,
    pub winners: u32,
    pub duration_secs: u64,
    pub required_role: Option<u64>,
    pub min_account_age_days: u32,
    pub min_level: u32,
}

pub fn validate(input: &GiveawayInput) -> Result<(), String> {
    if input.prize.trim().is_empty() || input.prize.chars().count() > 200 {
        return Err("La récompense doit faire entre 1 et 200 caractères.".into());
    }
    if input.description.chars().count() > 1500 {
        return Err("Description trop longue (1500 caractères max).".into());
    }
    if !(1..=50).contains(&input.winners) {
        return Err("Le nombre de gagnants doit être entre 1 et 50.".into());
    }
    if !(30..=60 * 86_400).contains(&input.duration_secs) {
        return Err("La durée doit être comprise entre 30 secondes et 60 jours.".into());
    }
    if input.min_account_age_days > 3650 || input.min_level > 1000 {
        return Err("Conditions invalides.".into());
    }
    Ok(())
}

pub async fn create(state: &BotState, input: GiveawayInput) -> Result<GiveawayRow, String> {
    validate(&input)?;
    let (seed, commitment) = new_seed();
    let row = state
        .db
        .create_giveaway(&NewGiveaway {
            guild_id: input.guild as i64,
            channel_id: input.channel as i64,
            host_id: input.host as i64,
            prize: input.prize.trim().to_string(),
            description: input.description.trim().to_string(),
            winners_count: input.winners as i64,
            required_role_id: input.required_role.map(|r| r as i64),
            min_account_age_days: input.min_account_age_days as i64,
            min_level: input.min_level as i64,
            seed,
            commitment,
            ends_at: now() + input.duration_secs as i64,
        })
        .await
        .map_err(|e| e.to_string())?;
    let cfg = state.config(input.guild).await;
    let msg = CreateMessage::new().embed(embed(&row, 0, &cfg.giveaways.color)).components(components(&row, false));
    match cid(input.channel).send_message(state.d(), msg).await {
        Ok(m) => {
            state.db.set_giveaway_message(row.id, m.id.get() as i64).await.map_err(|e| e.to_string())?;
        }
        Err(e) => {
            let _ = state.db.delete_giveaway(input.guild as i64, row.id).await;
            return Err(format!("Impossible d'envoyer le giveaway dans ce salon : {e}"));
        }
    }
    log(
        state,
        LogEntry::new(input.guild, LogCategory::Giveaways, "giveaway_start", format!("Giveaway #{} lancé : {}", row.id, row.prize))
            .actor(input.host)
            .details(json!({ "salon": format!("<#{}>", input.channel), "gagnants": input.winners, "fin": format!("<t:{}:R>", row.ends_at) })),
    )
    .await;
    Ok(state.db.get_giveaway(row.id).await.ok().flatten().unwrap_or(row))
}

pub fn embed(g: &GiveawayRow, entries: i64, color: &str) -> CreateEmbed {
    let mut desc = String::new();
    if !g.description.is_empty() {
        desc.push_str(&g.description);
        desc.push_str("\n\n");
    }
    let running = g.status == "running";
    if running {
        desc.push_str(&format!("⏰ Fin : <t:{0}:R> (<t:{0}:f>)\n", g.ends_at));
    } else {
        desc.push_str(&format!("⏰ Terminé <t:{}:R>\n", g.ends_at));
    }
    desc.push_str(&format!("🏆 Gagnant(s) : **{}**\n👤 Organisé par <@{}>\n🎟️ Participants : **{}**\n", g.winners_count, g.host_id as u64, entries));
    let mut conds = Vec::new();
    if let Some(r) = g.required_role_id {
        conds.push(format!("rôle <@&{}>", r as u64));
    }
    if g.min_account_age_days > 0 {
        conds.push(format!("compte de plus de {} jours", g.min_account_age_days));
    }
    if g.min_level > 0 {
        conds.push(format!("niveau {} minimum", g.min_level));
    }
    if !conds.is_empty() {
        desc.push_str(&format!("📋 Conditions : {}\n", conds.join(", ")));
    }
    if !running {
        let winners = g.winner_ids();
        if winners.is_empty() {
            desc.push_str("\n**Aucun participant valide.**");
        } else {
            desc.push_str(&format!("\n🎉 **Gagnant(s) :** {}", winners.iter().map(|w| format!("<@{w}>")).collect::<Vec<_>>().join(", ")));
        }
    }
    let footer = match g.public_seed() {
        Some(seed) => format!("Giveaway #{} • Graine : {}", g.id, seed),
        None => format!("Giveaway #{} • Engagement : {}", g.id, g.commitment),
    };
    CreateEmbed::new()
        .title(format!("🎉 {}", truncate(&g.prize, 240)))
        .description(truncate(&desc, 4000))
        .color(if running { parse_color(color) } else { 0x334155 })
        .footer(CreateEmbedFooter::new(footer))
}

pub fn components(g: &GiveawayRow, ended: bool) -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![CreateButton::new(format!("{BUTTON_PREFIX}{}", g.id))
        .label(if ended { "Terminé" } else { "Participer" })
        .emoji('🎉')
        .style(if ended { ButtonStyle::Secondary } else { ButtonStyle::Primary })
        .disabled(ended)])]
}

/// Rafraîchit l'embed (nombre de participants / état).
pub async fn refresh_message(state: &BotState, g: &GiveawayRow) {
    let Some(mid) = g.message_id else { return };
    let entries = state.db.count_entries(g.id).await.unwrap_or(0);
    let cfg = state.config(g.guild_id as u64).await;
    let ended = g.status != "running";
    let edit = EditMessage::new().embed(embed(g, entries, &cfg.giveaways.color)).components(components(g, ended));
    if let Err(e) = cid(g.channel_id as u64).edit_message(state.d(), MessageId::new(mid as u64), edit).await {
        tracing::debug!("mise à jour giveaway {} : {e}", g.id);
    }
}

/// Termine un giveaway : tirage, annonce, MP aux gagnants.
pub async fn end(state: &BotState, id: i64, by: Option<u64>) -> Result<GiveawayRow, String> {
    let g = state.db.get_giveaway(id).await.map_err(|e| e.to_string())?.ok_or("Giveaway introuvable")?;
    if g.status != "running" {
        return Err("Ce giveaway est déjà terminé.".into());
    }
    let entries = state.db.giveaway_entries(id).await.map_err(|e| e.to_string())?;
    let winners = draw(&g.seed, &entries, g.winners_count as usize, 0);
    if !state.db.finish_giveaway(id, &winners, "ended").await.map_err(|e| e.to_string())? {
        return Err("Ce giveaway est déjà terminé.".into());
    }
    let g = state.db.get_giveaway(id).await.map_err(|e| e.to_string())?.ok_or("Giveaway introuvable")?;
    refresh_message(state, &g).await;
    announce(state, &g, &winners, false).await;
    log(
        state,
        LogEntry::new(g.guild_id as u64, LogCategory::Giveaways, "giveaway_end", format!("Giveaway #{} terminé : {}", g.id, g.prize))
            .actor(by)
            .details(json!({ "participants": entries.len(), "gagnants": winners.iter().map(|w| format!("<@{w}>")).collect::<Vec<_>>().join(" "), "graine": g.seed })),
    )
    .await;
    Ok(g)
}

/// Relance le tirage pour `count` nouveaux gagnants, en excluant les gagnants précédents.
pub async fn reroll(state: &BotState, id: i64, count: u32, by: Option<u64>) -> Result<Vec<u64>, String> {
    let g = state.db.get_giveaway(id).await.map_err(|e| e.to_string())?.ok_or("Giveaway introuvable")?;
    if g.status == "running" {
        return Err("Le giveaway n'est pas encore terminé.".into());
    }
    let previous = g.winner_ids();
    let entries: Vec<u64> = state.db.giveaway_entries(id).await.map_err(|e| e.to_string())?.into_iter().filter(|e| !previous.contains(e)).collect();
    if entries.is_empty() {
        return Err("Aucun autre participant disponible.".into());
    }
    // Décalage déterministe : chaque relance utilise des tours distincts du tirage initial.
    let offset = 1_000_000 * (g.rerolls as u64 + 1);
    let new = draw(&g.seed, &entries, count.clamp(1, 50) as usize, offset);
    let mut all = previous.clone();
    all.extend(new.iter().copied());
    state.db.set_reroll(id, &all).await.map_err(|e| e.to_string())?;
    let g = state.db.get_giveaway(id).await.map_err(|e| e.to_string())?.ok_or("Giveaway introuvable")?;
    refresh_message(state, &g).await;
    announce(state, &g, &new, true).await;
    log(
        state,
        LogEntry::new(g.guild_id as u64, LogCategory::Giveaways, "giveaway_reroll", format!("Nouveau tirage pour le giveaway #{}", g.id))
            .actor(by)
            .details(json!({ "nouveaux_gagnants": new.iter().map(|w| format!("<@{w}>")).collect::<Vec<_>>().join(" ") })),
    )
    .await;
    Ok(new)
}

async fn announce(state: &BotState, g: &GiveawayRow, winners: &[u64], reroll: bool) {
    let d = state.d();
    let channel = cid(g.channel_id as u64);
    let content = if winners.is_empty() {
        format!("Le giveaway **{}** est terminé, mais aucun participant valide n'a été trouvé.", g.prize)
    } else {
        let mentions = winners.iter().map(|w| format!("<@{w}>")).collect::<Vec<_>>().join(", ");
        if reroll {
            format!("🔄 Nouveau tirage ! Félicitations {mentions}, vous remportez **{}** !", g.prize)
        } else {
            format!("🎉 Félicitations {mentions} ! Vous remportez **{}** !", g.prize)
        }
    };
    let mut msg = CreateMessage::new().content(content).allowed_mentions(CreateAllowedMentions::new().users(winners.iter().map(|w| UserId::new(*w))));
    if let Some(mid) = g.message_id {
        msg = msg.reference_message(MessageReference::from((channel, MessageId::new(mid as u64))));
    }
    if let Err(e) = channel.send_message(d, msg).await {
        super::logs::error(state, g.guild_id as u64, "annonce des gagnants", e).await;
    }
    let cfg = state.config(g.guild_id as u64).await;
    if cfg.giveaways.dm_winners {
        let guild_name = d.cache.guild(GuildId::new(g.guild_id as u64)).map(|x| x.name.clone()).unwrap_or_default();
        for w in winners {
            if let Ok(dm) = UserId::new(*w).create_dm_channel(d).await {
                let _ = dm
                    .send_message(d, CreateMessage::new().embed(CreateEmbed::new().title("🎉 Vous avez gagné !").description(format!("Vous remportez **{}** sur **{}**. Contactez l'organisateur <@{}>.", g.prize, guild_name, g.host_id as u64)).color(0x8B5CF6)))
                    .await;
            }
        }
    }
}

/// Clic sur le bouton « Participer ».
pub async fn on_button(state: &BotState, comp: &ComponentInteraction, id: i64) -> String {
    let Ok(Some(g)) = state.db.get_giveaway(id).await else { return "Giveaway introuvable.".into() };
    if g.status != "running" || g.ends_at <= now() {
        return "Ce giveaway est terminé.".into();
    }
    let user = &comp.user;
    if user.bot {
        return "Les bots ne peuvent pas participer.".into();
    }
    let member = comp.member.as_ref();
    if let Some(role) = g.required_role_id {
        let has = member.map(|m| m.roles.iter().any(|r| r.get() == role as u64)).unwrap_or(false);
        if !has {
            return format!("Vous devez avoir le rôle <@&{}> pour participer.", role as u64);
        }
    }
    if g.min_account_age_days > 0 {
        let age = (now() - user.id.created_at().unix_timestamp()) / 86_400;
        if age < g.min_account_age_days {
            return format!("Votre compte doit avoir au moins {} jours.", g.min_account_age_days);
        }
    }
    if g.min_level > 0 {
        let lvl = state.db.get_level(g.guild_id, user.id.get() as i64).await.ok().flatten().map(|l| l.level).unwrap_or(0);
        if lvl < g.min_level {
            return format!("Vous devez être niveau {} minimum (vous êtes niveau {lvl}).", g.min_level);
        }
    }
    match state.db.toggle_entry(id, user.id.get() as i64).await {
        Ok(true) => {
            state.giveaway_dirty.insert(id);
            "🎉 Participation enregistrée ! Cliquez à nouveau pour vous retirer.".into()
        }
        Ok(false) => {
            state.giveaway_dirty.insert(id);
            "Vous ne participez plus à ce giveaway.".into()
        }
        Err(e) => format!("Erreur : {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_is_deterministic_and_unique() {
        let (seed, commit) = new_seed();
        assert!(verify_commitment(&seed, &commit));
        let entries: Vec<u64> = (1..=100).collect();
        let a = draw(&seed, &entries, 5, 0);
        let mut shuffled = entries.clone();
        shuffled.reverse();
        let b = draw(&seed, &shuffled, 5, 0);
        assert_eq!(a, b, "l'ordre des participants ne doit pas influencer le tirage");
        let mut dedup = a.clone();
        dedup.sort();
        dedup.dedup();
        assert_eq!(dedup.len(), 5);
    }

    #[test]
    fn draw_handles_small_pools() {
        assert_eq!(draw("00", &[7], 3, 0), vec![7]);
        assert!(draw("00", &[], 3, 0).is_empty());
    }
}
