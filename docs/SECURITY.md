# Sécurité

## Projet

- **Secrets** : uniquement via variables d'environnement (`.env` ignoré par git). `Settings` masque le token et le secret OAuth dans les logs (`Debug` personnalisé).
- **Authentification** : Discord OAuth2 (`identify guilds`) avec paramètre `state` aléatoire lié à un cookie HttpOnly à usage unique.
- **Sessions** : jeton aléatoire de 32 octets dans un cookie `HttpOnly`, `SameSite=Lax`, `Secure` configurable ; seul son **SHA-256** est stocké en base ; expiration configurable, purge automatique.
- **Autorisation** : le panel et toutes les commandes slash sont réservés au créateur du serveur et aux administrateurs (`ADMINISTRATOR`). Chaque route `/guilds/:gid/*` le vérifie (liste rafraîchie toutes les 5 min) et que le bot y est présent. Les salons, rôles et membres cibles sont vérifiés comme appartenant au serveur.
- **CSRF** : toute requête non-GET exige l'en-tête `X-Nexus-Csrf: 1` (impossible à poser cross-origin sans CORS) et une origine égale à `FRONTEND_URL` si l'en-tête `Origin` est présent.
- **Injections** : SQL exclusivement paramétré (sqlx, `QueryBuilder::push_bind`) ; colonnes de statistiques en liste blanche ; regex utilisateur avec limite de taille ; mentions des messages du bot restreintes aux utilisateurs (pas de `@everyone` / rôles).
- **Validation** : chaque section de configuration est bornée côté serveur (`GuildConfig::validate`), les corps sont limités à 1 Mo.
- **Limitation de débit** : par IP, fenêtre d'une minute (`RATE_LIMIT_PER_MINUTE`, 15/min sur `/auth/*`).
- **En-têtes** : CSP stricte (`script-src 'self'`, `frame-ancestors 'none'`…), `X-Frame-Options: DENY`, `nosniff`, `Referrer-Policy`.

## Garde-fous de la protection

- Le propriétaire, la liste blanche (utilisateurs/rôles) et le bot ne sont **jamais** sanctionnés automatiquement. Les administrateurs restent surveillés par l'anti-nuke (un compte admin compromis est le vecteur principal) ; l'AutoMod ignore les membres ayant « Gérer les messages ». Le bot ne peut de toute façon agir que sur des membres placés sous son rôle.
- **Aucun bannissement automatique par la protection** : les seuls bans automatiques possibles sont ceux qu'un administrateur a explicitement configurés (liste noire avec action « ban », ou palier « ban » des sanctions progressives après N avertissements).
- Réponses proportionnées et configurables : alerte → timeout → quarantaine (rôles sauvegardés et restaurables) → kick.
- Délai de 30 s par utilisateur entre deux sanctions automatiques (pas de cascade).
- Vérification de la hiérarchie des rôles avant toute action.
- Honeypot : deux modes. **Score** (seuil > 1) : score cumulatif sur 24 h (liens, mentions, compte récent…), un seul signal ambigu ne suffit pas. **Strict** (seuil 1, choisi par l'administrateur et utilisé par la sécurité recommandée) : le salon porte un avertissement explicite, tout message est supprimé et son auteur expulsé (kick, jamais ban). Administrateurs, créateur, liste blanche et exemptions ne sont jamais sanctionnés.
- Lockdown : niveau de vérification et permissions d'écriture **restaurés** à la fin (manuelle ou automatique).
- Toute action automatique est journalisée (catégories Sécurité / Anti-raid) et alertée.
