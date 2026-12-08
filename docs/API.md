# API REST

Préfixe `/api`. Authentification par cookie de session ; les requêtes non-GET exigent `X-Nexus-Csrf: 1`.
Erreurs : `{ "error": "message", "details": [...] }` (400 requête invalide, 401 non connecté, 403 accès refusé, 404, 422 validation, 429 débit).

| Méthode | Route | Description |
|---|---|---|
| GET | `/health` | état du service |
| GET | `/auth/login` · `/auth/callback` | flux OAuth2 Discord |
| POST | `/auth/logout` · GET `/auth/me` | session |
| GET | `/guilds` | serveurs gérables (+ lien d'invitation) |
| GET | `/guilds/:gid/overview` · `/meta` · `/stats?days=` | tableau de bord, salons/rôles, statistiques |
| POST | `/guilds/:gid/users` · GET `/members/search?q=` | résolution d'utilisateurs, recherche |
| GET/PUT | `/guilds/:gid/config` | configuration complète (import) |
| PUT | `/guilds/:gid/config/:section` | une section (`security`, `honeypot`, `boost`, `welcome`, `goodbye`, `counter`, `member_updates`, `logs`, `moderation`, `automod`, `tickets`, `suggestions`, `levels`, `auto_reactions`, `giveaways`) |
| POST | `/guilds/:gid/config/reset` | valeurs par défaut |
| GET | `/guilds/:gid/security/status` · `/quarantines` · `/honeypot` | sécurité |
| POST | `/guilds/:gid/security/lockdown` `{active, reason?, minutes?}` | lockdown |
| POST | `/guilds/:gid/security/quarantines/:uid/release` | libération |
| GET | `/guilds/:gid/moderation/sanctions?user=&kind=` · `/bans` | historique, bannis |
| POST | `/guilds/:gid/moderation/action` `{kind, user_id, reason?, duration_minutes?, delete_message_days?}` | sanction |
| POST | `/guilds/:gid/moderation/sanctions/:id/revoke` | révocation |
| POST | `/guilds/:gid/moderation/channels/:cid/lock` `{locked}` · `/purge` `{amount, user_id?}` | salons |
| GET/POST | `/guilds/:gid/giveaways` | liste, création |
| GET/DELETE | `/guilds/:gid/giveaways/:id` | détail (participants, vérification), suppression |
| POST | `/guilds/:gid/giveaways/:id/end` · `/reroll` `{count?}` | fin, relance |
| GET | `/guilds/:gid/boosters` · POST `/boost/test` | boosts |
| GET | `/guilds/:gid/welcome/preview.png` · POST `/welcome/test` | bienvenue |
| GET | `/guilds/:gid/tickets?status=` · `/tickets/:id` | tickets |
| POST | `/guilds/:gid/tickets/panel` `{channel_id}` · `/tickets/:id/close` | panneau, fermeture |
| CRUD | `/guilds/:gid/autoresponders[/:id]` · `/scheduled[/:id]` | automatisations |
| GET | `/guilds/:gid/suggestions` · POST `/suggestions/:id/review` `{status, note?}` | suggestions |
| GET/DELETE | `/guilds/:gid/levels?page=` · DELETE `/levels/:uid` | classement, réinitialisation |
| GET | `/guilds/:gid/channels/:cid/permissions` | permissions d'un salon (texte, vocal, conférence, catégorie…) |
| PUT/DELETE | `/guilds/:gid/channels/:cid/permissions/:role\|member/:id` `{allow, deny}` | modifier / retirer une permission spécifique |
| POST | `/guilds/:gid/verification/setup` `{restrict}` · `/verification/panel` · `/verification/unrestrict` | processus d'accueil |
| POST | `/guilds/:gid/security/recommended` | sécurité recommandée en un clic |
| GET | `/guilds/:gid/logs?category=&search=&user=&before=&limit=` | journaux |
| WS | `/guilds/:gid/ws` | évènements en temps réel |
