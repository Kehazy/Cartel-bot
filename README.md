# Le Cartel

Bot Discord multifonction (Rust / Serenity) avec dashboard web (React + TypeScript + Tailwind).
Accès réservé au **créateur du serveur et aux administrateurs** (commandes et panel).
Un seul binaire `nexus` exécute le bot **et** l'API/dashboard ; ils partagent le même cache Discord et la même base SQLite.

| Module | Contenu |
|---|---|
| Sécurité | anti-raid (arrivées massives, comptes récents, bots non autorisés), anti-spam / flood / mentions, anti-phishing, anti-invitations, anti-webhook, anti-nuke (journal d'audit), lockdown auto/manuel, quarantaine avec restauration des rôles, liste blanche / noire |
| Salons & permissions | édition des permissions des salons textuels, vocaux, conférences et catégories (rôles et membres), préréglages Privé / Lecture seule / Public |
| Processus d'accueil | vérification par bouton « J'accepte le règlement », rôle vérifié, âge minimum du compte, masquage des salons aux non-vérifiés |
| Sécurité recommandée | un clic : rôle de quarantaine isolé, salon-piège, salon d'alertes, seuils anti-raid / anti-nuke éprouvés |
| Honeypot | salons-pièges avec score cumulatif sur 24 h, exemptions, historique, sanctions configurables |
| Modération | `/ban /unban /kick /timeout /untimeout /warn /warnings /clear /purge /slowmode /lock /unlock /nick`, sanctions progressives, historique révocable, actions depuis le panel |
| Notifications | boosts (embed, rôle de remerciement), bienvenue (embed, MP, image générée, autorôles), départs, compteur de membres, changements de profil / serveur |
| Giveaways | `/giveaway` ou panel, participation par bouton, conditions (rôle, âge du compte, niveau), **tirage vérifiable** (commit-reveal SHA-256), relance, historique |
| Automatisations | AutoMod, réponses automatiques (exact / contient / commence par / regex), messages programmés, réactions automatiques, tickets avec transcription, suggestions avec votes, niveaux/XP avec récompenses |
| Journaux | 9 catégories, chacune vers un salon Discord, tout est enregistré en base et diffusé en temps réel (WebSocket) |

## Prérequis

- Rust ≥ 1.85 (`rustup`), Node.js ≥ 20
- Une application Discord : <https://discord.com/developers/applications>

## 1. Configurer l'application Discord

1. **Bot** → *Reset Token* → copiez le token (il ne doit **jamais** être partagé ni commité).
2. **Bot** → *Privileged Gateway Intents* : activez **Server Members Intent** et **Message Content Intent**.
3. **OAuth2** → copiez *Client ID* et *Client Secret*, et ajoutez la redirection
   `http://localhost:8080/api/auth/callback` (en production : `https://votre-domaine/api/auth/callback`).

## 2. Configuration locale

```powershell
Copy-Item .env.example .env
```

Renseignez `DISCORD_TOKEN`, `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET` dans `.env`.
Le démarrage échoue volontairement tant qu'une valeur vaut `CHANGE_ME`.
Pour le développement, `DEV_GUILD_ID` enregistre les commandes slash instantanément sur un serveur de test.

## 3. Lancer en développement

Terminal 1 — bot + API (port 8080) :

```powershell
cargo run
```

Terminal 2 — dashboard avec rechargement à chaud (port 5173, proxy `/api` vers 8080) :

```powershell
cd frontend; npm install; npm run dev
```

Ouvrez <http://localhost:5173>, connectez-vous avec Discord, puis invitez le bot depuis la liste des serveurs.

## 4. Production

```powershell
cd frontend; npm ci; npm run build; cd ..
```

```powershell
cargo build --release
```

Le binaire `target/release/nexus` sert le dashboard compilé (`STATIC_DIR=frontend/dist`) et l'API sur la même origine.
Placez-le derrière un reverse proxy HTTPS (Caddy, Nginx…) avec support WebSocket, et définissez :
`FRONTEND_URL=https://votre-domaine`, `OAUTH_REDIRECT_URI=https://votre-domaine/api/auth/callback`, `COOKIE_SECURE=true`.
Sauvegardez le dossier `data/` (base SQLite).

## Tests

```powershell
cargo test --workspace
```

```powershell
cd frontend; npm run build
```

Les tests couvrent : parsing des durées, validation de la configuration, détection phishing, AutoMod, tirage vérifiable,
référentiels SQLite (sanctions, giveaways, suggestions, niveaux, messages programmés), limitation de débit, et la sécurité HTTP
(401 sans session ou avec session forgée, 403 CSRF / origine étrangère, flux OAuth2 `state`, en-têtes de sécurité, fallback SPA).

## Structure

```
nexus-bot/
├── src/main.rs        binaire unique (bot + API)
├── core/              configuration, types partagés, bus d'évènements
├── database/          accès SQLite (sqlx), requêtes paramétrées
├── migrations/        schéma SQL
├── bot/               Serenity : évènements, commandes slash, modules
├── backend/           Axum : OAuth2, sessions, API REST, WebSocket
├── frontend/          dashboard React + TypeScript + Tailwind
├── config/            liste de domaines de phishing
├── docs/              architecture, sécurité, API, tirage vérifiable
└── tests/             tests d'intégration
```

Voir [docs/](docs/) pour le détail.
