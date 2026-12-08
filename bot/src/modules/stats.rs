use nexus_core::today;
use nexus_db::StatField;

use crate::BotState;

pub async fn incr(state: &BotState, guild: u64, field: StatField) {
    if let Err(e) = state.db.incr_stat(guild as i64, &today(), field, 1).await {
        tracing::warn!("statistiques : {e:#}");
    }
}

/// Compteur de messages en mémoire (évite une écriture SQL par message).
pub fn count_message(state: &BotState, guild: u64) {
    *state.message_counter.entry(guild).or_insert(0) += 1;
}

pub async fn flush_messages(state: &BotState) {
    let day = today();
    let keys: Vec<u64> = state.message_counter.iter().map(|e| *e.key()).collect();
    for g in keys {
        let Some((_, n)) = state.message_counter.remove(&g) else { continue };
        if n > 0 {
            if let Err(e) = state.db.incr_stat(g as i64, &day, StatField::Messages, n).await {
                tracing::warn!("statistiques messages : {e:#}");
            }
        }
    }
}
