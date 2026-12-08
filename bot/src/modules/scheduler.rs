//! Tâches périodiques : fin des giveaways, messages programmés, expiration des lockdowns,
//! rafraîchissement des embeds, compteur de membres, statistiques, nettoyage.

use nexus_core::{now, parse_color};
use serenity::all::*;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{giveaways, lockdown, notifications, stats};
use crate::util::{cid, safe_mentions};
use crate::BotState;

pub fn start(state: Arc<BotState>) {
    if state.scheduler_started.swap(true, Ordering::SeqCst) {
        return;
    }
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(5));
        let mut last_slow = Instant::now();
        let mut last_counter = Instant::now() - Duration::from_secs(3600);
        loop {
            tick.tick().await;
            run_fast(&state).await;
            if last_slow.elapsed() >= Duration::from_secs(60) {
                last_slow = Instant::now();
                run_slow(&state).await;
            }
            // Renommage des salons compteurs : au plus toutes les 6 minutes (limite Discord : 2 / 10 min).
            if last_counter.elapsed() >= Duration::from_secs(360) && !state.counter_dirty.is_empty() {
                last_counter = Instant::now();
                let guilds: Vec<u64> = state.counter_dirty.iter().map(|g| *g).collect();
                state.counter_dirty.clear();
                for g in guilds {
                    notifications::update_counter(&state, g).await;
                }
            }
        }
    });
}

async fn run_fast(state: &BotState) {
    // Giveaways arrivés à échéance.
    match state.db.due_giveaways().await {
        Ok(list) => {
            for g in list {
                if let Err(e) = giveaways::end(state, g.id, None).await {
                    tracing::warn!("fin du giveaway {} : {e}", g.id);
                }
            }
        }
        Err(e) => tracing::error!("giveaways : {e:#}"),
    }

    // Rafraîchissement des compteurs de participants.
    let dirty: Vec<i64> = state.giveaway_dirty.iter().map(|g| *g).collect();
    for id in dirty {
        state.giveaway_dirty.remove(&id);
        if let Ok(Some(g)) = state.db.get_giveaway(id).await {
            giveaways::refresh_message(state, &g).await;
        }
    }

    // Messages programmés / automatiques.
    match state.db.due_scheduled().await {
        Ok(list) => {
            for row in list {
                let mut msg = CreateMessage::new().allowed_mentions(safe_mentions());
                if !row.content.trim().is_empty() {
                    msg = msg.content(&row.content);
                }
                if !row.embed_title.is_empty() || !row.embed_description.is_empty() {
                    let mut e = CreateEmbed::new().color(parse_color(&row.embed_color));
                    if !row.embed_title.is_empty() {
                        e = e.title(&row.embed_title);
                    }
                    if !row.embed_description.is_empty() {
                        e = e.description(&row.embed_description);
                    }
                    msg = msg.embed(e);
                }
                if let Err(e) = cid(row.channel_id as u64).send_message(state.d(), msg).await {
                    super::logs::error(state, row.guild_id as u64, &format!("message programmé #{}", row.id), e).await;
                }
                if let Err(e) = state.db.mark_scheduled_run(&row).await {
                    tracing::error!("message programmé : {e:#}");
                }
            }
        }
        Err(e) => tracing::error!("messages programmés : {e:#}"),
    }

    // Lockdowns expirés.
    if let Ok(list) = state.db.expired_lockdowns().await {
        for l in list {
            let _ = lockdown::deactivate(state, l.guild_id as u64, None).await;
        }
    }
}

async fn run_slow(state: &BotState) {
    stats::flush_messages(state).await;
    state.trackers.cleanup();
    let _ = state.db.prune_sessions().await;
    // Rétention des journaux : 90 jours.
    let _ = state.db.prune_events(now() - 90 * 86_400).await;
    // Synchronisation des infos serveur pour le dashboard.
    let d = state.d();
    for gid in d.cache.guilds() {
        let info = d.cache.guild(gid).map(|g| (g.name.clone(), g.icon.map(|i| i.to_string()), g.member_count));
        if let Some((name, icon, count)) = info {
            let _ = state.db.upsert_guild(gid.get() as i64, &name, icon.as_deref(), count as i64).await;
        }
    }
}
