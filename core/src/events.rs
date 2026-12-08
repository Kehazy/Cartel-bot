use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::Sf;

/// Catégories de journaux : chacune peut être routée vers un salon Discord différent.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum LogCategory {
    Moderation,
    Security,
    Antiraid,
    Members,
    Boosts,
    Giveaways,
    Server,
    Automations,
    Errors,
}

impl LogCategory {
    pub const ALL: [LogCategory; 9] = [
        LogCategory::Moderation,
        LogCategory::Security,
        LogCategory::Antiraid,
        LogCategory::Members,
        LogCategory::Boosts,
        LogCategory::Giveaways,
        LogCategory::Server,
        LogCategory::Automations,
        LogCategory::Errors,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            LogCategory::Moderation => "moderation",
            LogCategory::Security => "security",
            LogCategory::Antiraid => "antiraid",
            LogCategory::Members => "members",
            LogCategory::Boosts => "boosts",
            LogCategory::Giveaways => "giveaways",
            LogCategory::Server => "server",
            LogCategory::Automations => "automations",
            LogCategory::Errors => "errors",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }

    pub fn color(self) -> u32 {
        match self {
            LogCategory::Moderation => 0xF59E0B,
            LogCategory::Security | LogCategory::Antiraid => 0xEF4444,
            LogCategory::Members => 0x3B82F6,
            LogCategory::Boosts => 0xF472B6,
            LogCategory::Giveaways => 0x8B5CF6,
            LogCategory::Server => 0x06B6D4,
            LogCategory::Automations => 0x10B981,
            LogCategory::Errors => 0x991B1B,
        }
    }
}

/// Évènement diffusé en temps réel vers le dashboard (WebSocket).
#[derive(Clone, Debug, Serialize)]
pub struct LiveEvent {
    pub guild_id: Sf,
    pub category: LogCategory,
    pub kind: String,
    pub message: String,
    pub user_id: Option<Sf>,
    pub actor_id: Option<Sf>,
    pub details: serde_json::Value,
    pub created_at: i64,
}

/// Bus d'évènements in-process (bot -> dashboard).
#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<LiveEvent>,
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(1024);
        Self { tx }
    }
    pub fn publish(&self, ev: LiveEvent) {
        let _ = self.tx.send(ev);
    }
    pub fn subscribe(&self) -> broadcast::Receiver<LiveEvent> {
        self.tx.subscribe()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}
