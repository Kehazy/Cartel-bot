# Architecture

```
            Discord Gateway ──► nexus-bot (Serenity EventHandler)
                                   │  modules/* (sécurité, honeypot, modération, giveaways…)
                                   │
   ┌───────────── BotState (Arc) ──┼── Http + Cache Discord partagés
   │  configs: DashMap (cache)     │
   │  trackers anti-raid (mémoire) │
   │  EventBus (broadcast)  ───────┼──► WebSocket /api/guilds/:gid/ws
   │  Db (SQLite, sqlx)            │
   └───────────────────────────────┴── nexus-backend (Axum) ◄── dashboard React
```

- **Crates** : `nexus-core` (Settings, `GuildConfig`, `Sf`, `EventBus`), `nexus-db` (référentiels), `nexus-bot`, `nexus-backend`, binaire `nexus`.
- **Configuration** : une ligne JSON par serveur (`guild_configs`), désérialisée avec valeurs par défaut (ajout de champs sans migration), mise en cache et invalidée à chaque `PUT /config/:section`. Toute modification depuis le panel prend effet immédiatement.
- **Évènements** : `modules::logs::log` écrit en base (`events`), diffuse sur l'`EventBus` (temps réel du panel) et envoie un embed dans le salon de la catégorie.
- **Planificateur** (`modules/scheduler.rs`) : toutes les 5 s — fin des giveaways, rafraîchissement des embeds, messages programmés, fin des lockdowns ; toutes les 60 s — compteurs de messages, nettoyage des traqueurs et sessions, rétention des évènements (90 j), synchronisation des serveurs.
- **Identifiants Discord** : stockés en `INTEGER`, sérialisés en chaînes dans l'API (précision JavaScript).

## Base de données

Voir `migrations/0001_init.sql` : `guilds`, `guild_configs`, `events`, `sanctions`, `giveaways`, `giveaway_entries`, `tickets`, `suggestions`, `suggestion_votes`, `levels`, `autoresponders`, `scheduled_messages`, `stats_daily`, `honeypot_hits`, `quarantines`, `lockdowns`, `sessions`.
SQLite en mode WAL ; migrations appliquées au démarrage.
