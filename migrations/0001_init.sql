-- NEXUS BOT : schéma initial (SQLite). Identifiants Discord stockés en INTEGER (i64), dates en secondes UNIX.

CREATE TABLE IF NOT EXISTS guilds (
    guild_id     INTEGER PRIMARY KEY,
    name         TEXT NOT NULL DEFAULT '',
    icon         TEXT,
    member_count INTEGER NOT NULL DEFAULT 0,
    active       INTEGER NOT NULL DEFAULT 1,
    joined_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS guild_configs (
    guild_id   INTEGER PRIMARY KEY,
    config     TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by INTEGER
);

CREATE TABLE IF NOT EXISTS events (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id   INTEGER NOT NULL,
    category   TEXT NOT NULL,
    kind       TEXT NOT NULL,
    message    TEXT NOT NULL DEFAULT '',
    user_id    INTEGER,
    actor_id   INTEGER,
    details    TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_events_guild ON events(guild_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_events_cat ON events(guild_id, category, id DESC);

CREATE TABLE IF NOT EXISTS sanctions (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id      INTEGER NOT NULL,
    user_id       INTEGER NOT NULL,
    moderator_id  INTEGER NOT NULL,
    kind          TEXT NOT NULL,
    reason        TEXT NOT NULL DEFAULT '',
    duration_secs INTEGER,
    source        TEXT NOT NULL DEFAULT 'command',
    active        INTEGER NOT NULL DEFAULT 1,
    created_at    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sanctions_user ON sanctions(guild_id, user_id);

CREATE TABLE IF NOT EXISTS giveaways (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id             INTEGER NOT NULL,
    channel_id           INTEGER NOT NULL,
    message_id           INTEGER,
    host_id              INTEGER NOT NULL,
    prize                TEXT NOT NULL,
    description          TEXT NOT NULL DEFAULT '',
    winners_count        INTEGER NOT NULL,
    required_role_id     INTEGER,
    min_account_age_days INTEGER NOT NULL DEFAULT 0,
    min_level            INTEGER NOT NULL DEFAULT 0,
    seed                 TEXT NOT NULL,
    commitment           TEXT NOT NULL,
    winners              TEXT NOT NULL DEFAULT '[]',
    status               TEXT NOT NULL DEFAULT 'running',
    rerolls              INTEGER NOT NULL DEFAULT 0,
    ends_at              INTEGER NOT NULL,
    created_at           INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_giveaways_status ON giveaways(status, ends_at);

CREATE TABLE IF NOT EXISTS giveaway_entries (
    giveaway_id INTEGER NOT NULL REFERENCES giveaways(id) ON DELETE CASCADE,
    user_id     INTEGER NOT NULL,
    entered_at  INTEGER NOT NULL,
    PRIMARY KEY (giveaway_id, user_id)
);

CREATE TABLE IF NOT EXISTS tickets (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id   INTEGER NOT NULL,
    number     INTEGER NOT NULL,
    channel_id INTEGER NOT NULL,
    user_id    INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'open',
    claimed_by INTEGER,
    transcript TEXT,
    created_at INTEGER NOT NULL,
    closed_at  INTEGER,
    closed_by  INTEGER
);
CREATE INDEX IF NOT EXISTS idx_tickets_guild ON tickets(guild_id, status);

CREATE TABLE IF NOT EXISTS suggestions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id    INTEGER NOT NULL,
    channel_id  INTEGER NOT NULL,
    message_id  INTEGER,
    user_id     INTEGER NOT NULL,
    content     TEXT NOT NULL,
    status      TEXT NOT NULL DEFAULT 'pending',
    upvotes     INTEGER NOT NULL DEFAULT 0,
    downvotes   INTEGER NOT NULL DEFAULT 0,
    reviewed_by INTEGER,
    review_note TEXT,
    created_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS suggestion_votes (
    suggestion_id INTEGER NOT NULL REFERENCES suggestions(id) ON DELETE CASCADE,
    user_id       INTEGER NOT NULL,
    vote          INTEGER NOT NULL,
    PRIMARY KEY (suggestion_id, user_id)
);

CREATE TABLE IF NOT EXISTS levels (
    guild_id   INTEGER NOT NULL,
    user_id    INTEGER NOT NULL,
    xp         INTEGER NOT NULL DEFAULT 0,
    level      INTEGER NOT NULL DEFAULT 0,
    messages   INTEGER NOT NULL DEFAULT 0,
    last_xp_at INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (guild_id, user_id)
);
CREATE INDEX IF NOT EXISTS idx_levels_rank ON levels(guild_id, xp DESC);

CREATE TABLE IF NOT EXISTS autoresponders (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id   INTEGER NOT NULL,
    trigger    TEXT NOT NULL,
    match_type TEXT NOT NULL DEFAULT 'contains',
    response   TEXT NOT NULL,
    reply      INTEGER NOT NULL DEFAULT 1,
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS scheduled_messages (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id          INTEGER NOT NULL,
    channel_id        INTEGER NOT NULL,
    content           TEXT NOT NULL DEFAULT '',
    embed_title       TEXT NOT NULL DEFAULT '',
    embed_description TEXT NOT NULL DEFAULT '',
    embed_color       TEXT NOT NULL DEFAULT '#8b5cf6',
    next_run          INTEGER NOT NULL,
    interval_minutes  INTEGER NOT NULL DEFAULT 0,
    enabled           INTEGER NOT NULL DEFAULT 1,
    last_run          INTEGER,
    created_at        INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sched_next ON scheduled_messages(enabled, next_run);

CREATE TABLE IF NOT EXISTS stats_daily (
    guild_id        INTEGER NOT NULL,
    day             TEXT NOT NULL,
    joins           INTEGER NOT NULL DEFAULT 0,
    leaves          INTEGER NOT NULL DEFAULT 0,
    messages        INTEGER NOT NULL DEFAULT 0,
    boosts          INTEGER NOT NULL DEFAULT 0,
    mod_actions     INTEGER NOT NULL DEFAULT 0,
    security_events INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (guild_id, day)
);

CREATE TABLE IF NOT EXISTS honeypot_hits (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id     INTEGER NOT NULL,
    user_id      INTEGER NOT NULL,
    channel_id   INTEGER NOT NULL,
    kind         TEXT NOT NULL,
    content      TEXT NOT NULL DEFAULT '',
    score        INTEGER NOT NULL,
    signals      TEXT NOT NULL DEFAULT '[]',
    action_taken TEXT NOT NULL DEFAULT 'alert',
    created_at   INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_honeypot_user ON honeypot_hits(guild_id, user_id, created_at);

CREATE TABLE IF NOT EXISTS quarantines (
    guild_id       INTEGER NOT NULL,
    user_id        INTEGER NOT NULL,
    previous_roles TEXT NOT NULL DEFAULT '[]',
    reason         TEXT NOT NULL DEFAULT '',
    created_at     INTEGER NOT NULL,
    PRIMARY KEY (guild_id, user_id)
);

CREATE TABLE IF NOT EXISTS lockdowns (
    guild_id              INTEGER PRIMARY KEY,
    reason                TEXT NOT NULL DEFAULT '',
    started_at            INTEGER NOT NULL,
    ends_at               INTEGER,
    previous_verification INTEGER,
    locked_channels       TEXT NOT NULL DEFAULT '[]'
);

CREATE TABLE IF NOT EXISTS sessions (
    token_hash          TEXT PRIMARY KEY,
    user_id             INTEGER NOT NULL,
    username            TEXT NOT NULL,
    avatar              TEXT,
    access_token        TEXT NOT NULL,
    guilds              TEXT NOT NULL DEFAULT '[]',
    guilds_refreshed_at INTEGER NOT NULL,
    expires_at          INTEGER NOT NULL,
    created_at          INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sessions_exp ON sessions(expires_at);
