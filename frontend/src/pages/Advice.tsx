import { Lightbulb, CheckCircle2, AlertTriangle, AlertOctagon, Info, ArrowRight, Wand2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Link } from 'react-router-dom'
import { useGuild } from '../context/GuildContext'
import { Badge, Button, Card, PageHeader, Spinner, cx } from '../components/ui'
import type { GuildConfig, GuildMeta, Section } from '../lib/types'

type Level = 'critical' | 'important' | 'tip'

interface Check {
  id: string
  level: Level
  title: string
  why: string
  ok: boolean
  /** Correction automatique : section à enregistrer avec sa nouvelle valeur. */
  fix?: { label: string; section: Section; value: (c: GuildConfig) => GuildConfig[Section] }
  /** Sinon : page du panel où corriger. */
  link?: { to: string; label: string }
}

const LEVEL: Record<Level, { label: string; tone: 'red' | 'amber' | 'blue'; icon: typeof Info }> = {
  critical: { label: 'Critique', tone: 'red', icon: AlertOctagon },
  important: { label: 'Important', tone: 'amber', icon: AlertTriangle },
  tip: { label: 'Conseil', tone: 'blue', icon: Info },
}

function checks(c: GuildConfig, meta: GuildMeta): Check[] {
  const s = c.security
  const roleExists = (id: string | null) => !!id && meta.roles.some((r) => r.id === id)
  const channelExists = (id: string | null) => !!id && meta.channels.some((ch) => ch.id === id)
  const above = (id: string | null) => {
    const r = meta.roles.find((x) => x.id === id)
    return !!r && r.position >= meta.bot_top_role_position
  }
  const managedRoles = [s.quarantine_role, c.verification.role, c.boost.reward_role, ...c.welcome.autoroles, ...c.levels.rewards.map((r) => r.role)].filter(Boolean) as string[]
  const blocked = managedRoles.filter((r) => above(r))
  const sec = (fn: (x: GuildConfig['security']) => void) => (cfg: GuildConfig) => {
    const v = structuredClone(cfg.security)
    fn(v)
    return v
  }

  return [
    {
      id: 'security',
      level: 'critical',
      title: 'Activer la protection du serveur',
      why: 'Sans elle, aucune règle anti-raid, anti-spam ou anti-nuke n’est appliquée.',
      ok: s.enabled,
      link: { to: 'security', label: 'Appliquer la sécurité recommandée' },
    },
    {
      id: 'hierarchy',
      level: 'critical',
      title: 'Placer le rôle du bot au-dessus des rôles qu’il gère',
      why: blocked.length
        ? `Ces rôles sont au-dessus du bot : ${blocked.map((r) => meta.roles.find((x) => x.id === r)?.name).join(', ')}. Dans Discord → Paramètres du serveur → Rôles, faites glisser le rôle du bot plus haut.`
        : 'Le bot ne peut attribuer, retirer ni sanctionner qu’en dessous de son propre rôle.',
      ok: blocked.length === 0,
    },
    {
      id: 'quarantine',
      level: 'critical',
      title: 'Configurer un rôle de quarantaine',
      why: 'Permet d’isoler un compte suspect sans le bannir (ses rôles sont sauvegardés et restaurés).',
      ok: roleExists(s.quarantine_role),
      link: { to: 'security', label: 'Sécurité recommandée' },
    },
    {
      id: 'logs',
      level: 'important',
      title: 'Choisir un salon pour les alertes de sécurité',
      why: 'Les raids, tentatives de nuke et pièges déclenchés y sont signalés en temps réel.',
      ok: channelExists(c.logs.security) && channelExists(c.logs.antiraid),
      link: { to: 'logs', label: 'Salons de journaux' },
    },
    {
      id: 'honeypot',
      level: 'important',
      title: 'Mettre en place un salon piège (honeypot)',
      why: 'Les bots de raid écrivent partout : un salon piège les détecte et les expulse avant qu’ils ne fassent de dégâts.',
      ok: c.honeypot.enabled && c.honeypot.channels.some(channelExists),
      link: { to: 'security', label: 'Onglet Honeypot' },
    },
    {
      id: 'raid',
      level: 'important',
      title: 'Anti-raid : seuil réactif et lockdown automatique',
      why: 'Recommandé : 8 arrivées en 10 s maximum, nouveaux arrivants en quarantaine et lockdown automatique.',
      ok: s.join_raid.enabled && s.join_raid.joins <= 10 && s.join_raid.seconds >= 5 && s.join_raid.auto_lockdown && s.join_raid.action !== 'alert',
      fix: { label: 'Appliquer', section: 'security', value: sec((x) => Object.assign(x.join_raid, { enabled: true, joins: 8, seconds: 10, auto_lockdown: true, action: roleExists(s.quarantine_role) ? 'quarantine' : 'timeout' })) },
    },
    {
      id: 'nuke',
      level: 'important',
      title: 'Activer l’anti-nuke',
      why: 'Un compte administrateur piraté peut supprimer tous les salons en quelques secondes. L’anti-nuke retire ses rôles et déclenche un lockdown.',
      ok: s.anti_nuke.enabled && s.anti_nuke.action !== 'alert',
      fix: { label: 'Activer', section: 'security', value: sec((x) => Object.assign(x.anti_nuke, { enabled: true, action: 'strip_roles', trigger_lockdown: true })) },
    },
    {
      id: 'phishing',
      level: 'important',
      title: 'Bloquer les liens de phishing',
      why: 'Les faux liens « Nitro gratuit » sont la première cause de comptes volés.',
      ok: s.anti_phishing.enabled && s.anti_phishing.heuristics,
      fix: { label: 'Activer', section: 'security', value: sec((x) => Object.assign(x.anti_phishing, { enabled: true, heuristics: true })) },
    },
    {
      id: 'spam',
      level: 'important',
      title: 'Anti-spam et anti-mentions',
      why: 'Recommandé : 6 messages en 5 s maximum, 5 mentions par message, sanction par exclusion temporaire.',
      ok: s.anti_spam.enabled && s.anti_spam.max_messages <= 8 && s.anti_mention.enabled && s.anti_mention.max_mentions <= 6,
      fix: {
        label: 'Appliquer',
        section: 'security',
        value: sec((x) => {
          Object.assign(x.anti_spam, { enabled: true, max_messages: 6, seconds: 5 })
          Object.assign(x.anti_mention, { enabled: true, max_mentions: 5 })
          x.anti_flood.enabled = true
        }),
      },
    },
    {
      id: 'webhook',
      level: 'tip',
      title: 'Surveiller les webhooks et les bots ajoutés',
      why: 'Les webhooks abusifs et les bots non autorisés sont des vecteurs de raid fréquents.',
      ok: s.anti_webhook.enabled && s.anti_bot.enabled,
      fix: { label: 'Activer', section: 'security', value: sec((x) => { x.anti_webhook.enabled = true; x.anti_bot.enabled = true }) },
    },
    {
      id: 'age',
      level: 'tip',
      title: 'Signaler les comptes très récents',
      why: 'Un compte de moins de 3 jours est souvent un compte jetable. Recommandé : alerte seulement (signal ambigu).',
      ok: s.account_age.enabled && s.account_age.min_days >= 1,
      fix: { label: 'Activer', section: 'security', value: sec((x) => Object.assign(x.account_age, { enabled: true, min_days: 3 })) },
    },
    {
      id: 'lockdown',
      level: 'tip',
      title: 'Lockdown : relever le niveau de vérification',
      why: 'Pendant un lockdown, exiger un e-mail / téléphone vérifié bloque la plupart des comptes de raid.',
      ok: s.lockdown.raise_verification,
      fix: { label: 'Activer', section: 'security', value: sec((x) => { x.lockdown.raise_verification = true }) },
    },
    {
      id: 'alert_role',
      level: 'tip',
      title: 'Mentionner un rôle lors des alertes',
      why: 'Les administrateurs sont prévenus immédiatement d’un raid ou d’une tentative de nuke.',
      ok: roleExists(s.alert_role),
      link: { to: 'security', label: 'Onglet Listes & rôles' },
    },
    {
      id: 'verification',
      level: 'important',
      title: 'Activer le processus d’accueil (vérification)',
      why: 'Les nouveaux membres valident le règlement avant d’accéder aux salons : la plupart des bots de raid restent bloqués.',
      ok: c.verification.enabled && roleExists(c.verification.role) && channelExists(c.verification.channel),
      link: { to: 'welcome', label: 'Bienvenue → Vérification' },
    },
    {
      id: 'automod',
      level: 'tip',
      title: 'Activer l’AutoMod',
      why: 'Filtre les invitations vers d’autres serveurs et les messages en majuscules ou remplis d’émojis.',
      ok: c.automod.enabled,
      fix: { label: 'Activer', section: 'automod', value: (cfg) => ({ ...cfg.automod, enabled: true, block_invites: true }) },
    },
    {
      id: 'progressive',
      level: 'tip',
      title: 'Sanctions progressives',
      why: 'Recommandé : 3 avertissements → exclusion 1 h, 5 → exclusion 1 jour, 7 → expulsion. Avertissements expirant après 30 jours.',
      ok: c.moderation.progressive.length > 0,
      fix: {
        label: 'Appliquer',
        section: 'moderation',
        value: (cfg) => ({
          ...cfg.moderation,
          warn_expiry_days: cfg.moderation.warn_expiry_days || 30,
          progressive: [
            { warns: 3, action: 'timeout', duration_minutes: 60 },
            { warns: 5, action: 'timeout', duration_minutes: 1440 },
            { warns: 7, action: 'kick', duration_minutes: 60 },
          ],
        }),
      },
    },
    {
      id: 'modlogs',
      level: 'tip',
      title: 'Journaliser la modération et les arrivées',
      why: 'Garder une trace des sanctions, arrivées et départs aide à repérer les comportements suspects.',
      ok: channelExists(c.logs.moderation) && channelExists(c.logs.members),
      link: { to: 'logs', label: 'Salons de journaux' },
    },
    {
      id: 'welcome',
      level: 'tip',
      title: 'Message de bienvenue',
      why: 'Un accueil chaleureux améliore la rétention des nouveaux membres.',
      ok: c.welcome.enabled && channelExists(c.welcome.channel),
      link: { to: 'welcome', label: 'Bienvenue' },
    },
  ]
}

export default function AdvicePage() {
  const { guildId, config, meta, saveSection } = useGuild()
  const [busy, setBusy] = useState<string | null>(null)
  const list = useMemo(() => (config && meta ? checks(config, meta) : []), [config, meta])
  if (!config || !meta) return <Spinner />

  const weight = { critical: 3, important: 2, tip: 1 }
  const total = list.reduce((n, c) => n + weight[c.level], 0)
  const done = list.filter((c) => c.ok).reduce((n, c) => n + weight[c.level], 0)
  const score = Math.round((done / Math.max(1, total)) * 100)
  const todo = list.filter((c) => !c.ok).sort((a, b) => weight[b.level] - weight[a.level])
  const ok = list.filter((c) => c.ok)
  const fixable = todo.filter((c) => c.fix)

  const applyFix = async (c: Check) => {
    if (!c.fix) return
    setBusy(c.id)
    await saveSection(c.fix.section, c.fix.value(config) as never)
    setBusy(null)
  }
  const applyAll = async () => {
    setBusy('all')
    // Les corrections d'une même section sont cumulées avant l'enregistrement.
    let cfg = structuredClone(config)
    const sections = new Set<Section>()
    for (const c of fixable) {
      cfg = { ...cfg, [c.fix!.section]: c.fix!.value(cfg) }
      sections.add(c.fix!.section)
    }
    for (const s of sections) await saveSection(s, cfg[s] as never)
    setBusy(null)
  }
  const color = score >= 80 ? 'text-emerald-300' : score >= 50 ? 'text-amber-300' : 'text-red-300'

  return (
    <div className="space-y-6">
      <PageHeader title="Paramètres conseillés" description="Audit de votre configuration et réglages recommandés" icon={<Lightbulb className="h-6 w-6" />} />
      <Card>
        <div className="flex flex-wrap items-center gap-6">
          <div className="relative h-28 w-28">
            <svg viewBox="0 0 36 36" className="h-28 w-28 -rotate-90">
              <circle cx="18" cy="18" r="15.9" fill="none" stroke="currentColor" strokeWidth="3" className="text-ink-700" />
              <circle cx="18" cy="18" r="15.9" fill="none" stroke="url(#adv)" strokeWidth="3" strokeLinecap="round" strokeDasharray={`${score} 100`} />
              <defs>
                <linearGradient id="adv" x1="0" y1="0" x2="1" y2="1">
                  <stop offset="0%" stopColor="#8b5cf6" />
                  <stop offset="100%" stopColor="#3b82f6" />
                </linearGradient>
              </defs>
            </svg>
            <span className={cx('absolute inset-0 flex items-center justify-center text-2xl font-bold', color)}>{score}%</span>
          </div>
          <div className="min-w-0 flex-1">
            <p className="text-lg font-semibold text-white">{todo.length === 0 ? 'Configuration optimale 🎉' : `${todo.length} recommandation(s) à appliquer`}</p>
            <p className="text-sm text-slate-400">Score pondéré : les points critiques comptent triple, les importants double.</p>
          </div>
          {fixable.length > 0 && (
            <Button busy={busy === 'all'} icon={<Wand2 className="h-4 w-4" />} onClick={applyAll}>
              Corriger automatiquement ({fixable.length})
            </Button>
          )}
        </div>
      </Card>

      {todo.length > 0 && (
        <Card title="À améliorer">
          <div className="divide-y divide-white/5">
            {todo.map((c) => {
              const L = LEVEL[c.level]
              return (
                <div key={c.id} className="flex flex-wrap items-start gap-3 py-3">
                  <L.icon className={cx('mt-0.5 h-5 w-5 shrink-0', c.level === 'critical' ? 'text-red-400' : c.level === 'important' ? 'text-amber-300' : 'text-blue-300')} />
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <p className="font-medium text-slate-100">{c.title}</p>
                      <Badge tone={L.tone}>{L.label}</Badge>
                    </div>
                    <p className="mt-0.5 text-sm text-slate-400">{c.why}</p>
                  </div>
                  {c.fix ? (
                    <Button variant="secondary" busy={busy === c.id} onClick={() => applyFix(c)}>{c.fix.label}</Button>
                  ) : c.link ? (
                    <Link to={`/guild/${guildId}/${c.link.to}`} className="inline-flex items-center gap-1 rounded-xl bg-ink-700 px-3 py-2 text-sm text-slate-200 transition hover:bg-ink-600">
                      {c.link.label} <ArrowRight className="h-4 w-4" />
                    </Link>
                  ) : null}
                </div>
              )
            })}
          </div>
        </Card>
      )}

      {ok.length > 0 && (
        <Card title={`Déjà en place (${ok.length})`}>
          <div className="grid gap-2 md:grid-cols-2">
            {ok.map((c) => (
              <div key={c.id} className="flex items-center gap-2 rounded-xl bg-emerald-500/5 px-3 py-2 text-sm text-emerald-100">
                <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" /> {c.title}
              </div>
            ))}
          </div>
        </Card>
      )}
    </div>
  )
}
