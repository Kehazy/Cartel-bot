// Types partagés avec l'API Rust (identifiants Discord en chaînes).

export type Id = string

export type SecurityAction = 'alert' | 'timeout' | 'quarantine' | 'kick'
export type NukeAction = 'alert' | 'strip_roles' | 'kick'
export type AutomodAction = 'delete' | 'warn' | 'timeout'
export type ProgressiveAction = 'timeout' | 'kick' | 'ban'

export interface EmbedConfig {
  enabled: boolean
  title: string
  description: string
  color: string
  image_url: string
  thumbnail_avatar: boolean
  footer: string
}

export interface SecurityConfig {
  enabled: boolean
  alert_role: Id | null
  quarantine_role: Id | null
  timeout_minutes: number
  whitelist_users: Id[]
  whitelist_roles: Id[]
  blacklist_users: Id[]
  blacklist_action: 'kick' | 'ban'
  join_raid: { enabled: boolean; joins: number; seconds: number; action: SecurityAction; auto_lockdown: boolean }
  account_age: { enabled: boolean; min_days: number; flag_default_avatar: boolean; action: SecurityAction }
  anti_bot: { enabled: boolean; allowed_bots: Id[]; punish_adder: boolean }
  anti_spam: { enabled: boolean; max_messages: number; seconds: number; action: SecurityAction }
  anti_flood: { enabled: boolean; max_duplicates: number; seconds: number; max_lines: number; action: SecurityAction }
  anti_mention: { enabled: boolean; max_mentions: number; action: SecurityAction }
  anti_phishing: { enabled: boolean; extra_domains: string[]; heuristics: boolean; action: SecurityAction }
  anti_invite: { enabled: boolean; allow_own_server: boolean; action: SecurityAction }
  anti_webhook: { enabled: boolean; max_creations: number; max_messages: number; seconds: number }
  anti_nuke: {
    enabled: boolean
    seconds: number
    channel_delete: number
    channel_create: number
    role_delete: number
    role_create: number
    bans: number
    kicks: number
    guild_updates: number
    action: NukeAction
    trigger_lockdown: boolean
  }
  lockdown: { duration_minutes: number; raise_verification: boolean; lock_channels: Id[]; action_on_join: SecurityAction }
}

export interface HoneypotConfig {
  enabled: boolean
  channels: Id[]
  score_threshold: number
  action: SecurityAction
  delete_message: boolean
  watch_reactions: boolean
  exempt_users: Id[]
  exempt_roles: Id[]
}

export interface GuildConfig {
  security: SecurityConfig
  honeypot: HoneypotConfig
  boost: { enabled: boolean; channel: Id | null; message: string; embed: EmbedConfig; reward_role: Id | null }
  welcome: {
    enabled: boolean
    channel: Id | null
    message: string
    embed: EmbedConfig
    image: { enabled: boolean; background_color: string; accent_color: string; background_url: string; title: string; subtitle: string }
    dm_enabled: boolean
    dm_message: string
    autoroles: Id[]
    bot_autoroles: Id[]
  }
  goodbye: { enabled: boolean; channel: Id | null; message: string; embed: EmbedConfig }
  counter: { enabled: boolean; channel: Id | null; format: string }
  member_updates: { nicknames: boolean; roles: boolean; usernames: boolean; avatars: boolean }
  logs: Record<LogCategory, Id | null>
  moderation: {
    mod_roles: Id[]
    dm_users: boolean
    warn_expiry_days: number
    progressive: { warns: number; action: ProgressiveAction; duration_minutes: number }[]
  }
  automod: {
    enabled: boolean
    banned_words: string[]
    block_invites: boolean
    block_links: boolean
    allowed_domains: string[]
    max_caps_percent: number
    caps_min_length: number
    max_emojis: number
    action: AutomodAction
    timeout_minutes: number
    exempt_roles: Id[]
    exempt_channels: Id[]
  }
  tickets: {
    enabled: boolean
    category: Id | null
    support_roles: Id[]
    log_channel: Id | null
    panel_title: string
    panel_description: string
    button_label: string
    welcome_message: string
    max_open_per_user: number
  }
  suggestions: { enabled: boolean; channel: Id | null }
  levels: {
    enabled: boolean
    xp_min: number
    xp_max: number
    cooldown_seconds: number
    announce: boolean
    announce_channel: Id | null
    announce_message: string
    rewards: { level: number; role: Id }[]
    ignored_channels: Id[]
  }
  auto_reactions: { channel: Id | null; trigger: string; emojis: string[] }[]
  giveaways: { color: string; manager_role: Id | null; dm_winners: boolean }
  verification: {
    enabled: boolean
    channel: Id | null
    role: Id | null
    title: string
    description: string
    button_label: string
    color: string
    min_account_age_days: number
    restrict_unverified: boolean
  }
}

export type Section = keyof GuildConfig

export type LogCategory = 'moderation' | 'security' | 'antiraid' | 'members' | 'boosts' | 'giveaways' | 'server' | 'automations' | 'errors'

export interface Me {
  id: Id
  username: string
  avatar: string
}

export interface GuildSummary {
  id: Id
  name: string
  icon: string | null
  owner: boolean
  bot_present: boolean
  invite_url: string
}

export interface Channel {
  id: Id
  name: string
  kind: 'text' | 'voice' | 'category' | 'news' | 'stage' | 'forum' | 'other'
  parent_id: Id | null
  position: number
}

export interface Role {
  id: Id
  name: string
  color: string
  position: number
  managed: boolean
}

export interface GuildMeta {
  channels: Channel[]
  roles: Role[]
  bot_top_role_position: number
  bot_id: Id
}

export interface UserInfo {
  id: Id
  username: string
  display_name: string
  avatar: string
  bot: boolean
}

export interface EventRow {
  id: number
  guild_id: Id
  category: LogCategory
  kind: string
  message: string
  user_id: Id | null
  actor_id: Id | null
  details: string
  created_at: number
}

export interface LiveEvent {
  guild_id: Id
  category: LogCategory
  kind: string
  message: string
  user_id: Id | null
  actor_id: Id | null
  details: Record<string, unknown>
  created_at: number
}

export interface StatsRow {
  day: string
  joins: number
  leaves: number
  messages: number
  boosts: number
  mod_actions: number
  security_events: number
}

export interface Sanction {
  id: number
  user_id: Id
  moderator_id: Id
  kind: string
  reason: string
  duration_secs: number | null
  source: string
  active: boolean
  created_at: number
}

export interface Giveaway {
  id: number
  channel_id: Id
  message_id: Id | null
  host_id: Id
  prize: string
  description: string
  winners_count: number
  required_role_id: Id | null
  min_account_age_days: number
  min_level: number
  commitment: string
  seed: string | null
  status: 'running' | 'ended'
  rerolls: number
  ends_at: number
  created_at: number
  entries: number
  winner_ids: Id[]
  participants?: Id[]
  verification?: { commitment_valid: boolean; recomputed_winners: Id[]; algorithm: string }
}

export interface Ticket {
  id: number
  number: number
  channel_id: Id
  user_id: Id
  status: 'open' | 'closed'
  claimed_by: Id | null
  transcript: string | null
  created_at: number
  closed_at: number | null
  closed_by: Id | null
}

export interface Autoresponder {
  id: number
  trigger: string
  match_type: 'exact' | 'contains' | 'starts_with' | 'regex'
  response: string
  reply: boolean
  enabled: boolean
}

export interface Scheduled {
  id: number
  channel_id: Id
  content: string
  embed_title: string
  embed_description: string
  embed_color: string
  next_run: number
  interval_minutes: number
  enabled: boolean
  last_run: number | null
}

export interface Suggestion {
  id: number
  user_id: Id
  content: string
  status: 'pending' | 'considered' | 'accepted' | 'rejected'
  upvotes: number
  downvotes: number
  review_note: string | null
  created_at: number
}

export interface LevelEntry {
  user_id: Id
  xp: number
  level: number
  messages: number
  xp_into_level: number
  xp_for_next: number
}

export interface Lockdown {
  reason: string
  started_at: number
  ends_at: number | null
}

export interface Overview {
  guild: {
    id: Id
    name: string
    icon: string | null
    member_count: number
    boost_count: number
    boost_tier: number
    channels: number
    roles: number
    owner_id: Id
    created_at: number
    verification_level: number
  }
  stats: StatsRow[]
  totals_7d: Omit<StatsRow, 'day'>
  open_tickets: number
  running_giveaways: number
  lockdown: Lockdown | null
  raid_active: boolean
  recent_events: EventRow[]
  modules: Record<string, boolean>
  bot: { uptime_secs: number; guilds: number; phishing_domains: number }
}

export interface Quarantine {
  user_id: Id
  previous_roles: string
  reason: string
  created_at: number
}

export interface HoneypotHit {
  id: number
  user_id: Id
  channel_id: Id
  kind: string
  content: string
  score: number
  signals: string
  action_taken: string
  created_at: number
}

export interface ChannelPermissions {
  id: Id
  name: string
  kind: Channel['kind'] | 'other'
  parent_id: Id | null
  overwrites: { type: 'role' | 'member'; id: Id; allow: string; deny: string }[]
  editable: string
}

export interface SetupResult {
  steps: string[]
  config: GuildConfig
}
