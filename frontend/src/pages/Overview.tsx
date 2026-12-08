import { Users, Rocket, MessageSquare, Gavel, ShieldAlert, Ticket, Gift, LayoutDashboard, Lock, Radio, Clock, CheckCircle2, XCircle } from 'lucide-react'
import { useState } from 'react'
import { Area, AreaChart, Bar, BarChart, CartesianGrid, Legend, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts'
import { useGuild } from '../context/GuildContext'
import { Badge, Card, ErrorBox, PageHeader, Spinner, Stat, cx } from '../components/ui'
import { fmtDuration, useApi, useLiveEvents } from '../lib/hooks'
import type { LiveEvent, Overview, StatsRow } from '../lib/types'
import { EventItem } from './Logs'

const MODULE_LABELS: Record<string, string> = {
  security: 'Anti-raid',
  honeypot: 'Honeypot',
  welcome: 'Bienvenue',
  goodbye: 'Départs',
  boost: 'Boosts',
  automod: 'AutoMod',
  tickets: 'Tickets',
  suggestions: 'Suggestions',
  levels: 'Niveaux',
  counter: 'Compteur',
}

/** Complète les jours manquants pour un graphique continu sur 30 jours. */
function fillDays(rows: StatsRow[]): StatsRow[] {
  const map = new Map(rows.map((r) => [r.day, r]))
  const out: StatsRow[] = []
  for (let i = 29; i >= 0; i--) {
    const d = new Date(Date.now() - i * 86400000).toISOString().slice(0, 10)
    out.push(map.get(d) ?? { day: d, joins: 0, leaves: 0, messages: 0, boosts: 0, mod_actions: 0, security_events: 0 })
  }
  return out.map((r) => ({ ...r, day: r.day.slice(5).split('-').reverse().join('/') }))
}

const tooltipStyle = { background: '#0e0e1d', border: '1px solid rgba(139,92,246,0.3)', borderRadius: 12, color: '#e5e7f5' }

export default function OverviewPage() {
  const { guildId } = useGuild()
  const { data, error, loading, reload } = useApi<Overview>(`/guilds/${guildId}/overview`)
  const [live, setLive] = useState<LiveEvent[]>([])
  const connected = useLiveEvents(guildId, (e) => setLive((l) => [e, ...l].slice(0, 30)))

  if (loading && !data) return <Spinner />
  if (error || !data) return <ErrorBox message={error ?? 'Erreur'} onRetry={reload} />
  const chart = fillDays(data.stats)
  const t = data.totals_7d

  return (
    <div className="space-y-6">
      <PageHeader title={data.guild.name} description="Statistiques et activité du serveur" icon={<LayoutDashboard className="h-6 w-6" />} />

      {(data.lockdown || data.raid_active) && (
        <div className="animate-pulse-glow flex items-center gap-3 rounded-2xl border border-red-500/40 bg-red-500/10 p-4 text-red-100">
          <Lock className="h-5 w-5" />
          <span className="font-medium">{data.lockdown ? `Lockdown actif : ${data.lockdown.reason}` : 'Raid en cours détecté'}</span>
        </div>
      )}

      <div className="grid grid-cols-2 gap-4 xl:grid-cols-4">
        <Stat label="Membres" value={data.guild.member_count.toLocaleString('fr-FR')} icon={<Users className="h-4 w-4" />} sub={`+${t.joins} / -${t.leaves} sur 7 jours`} />
        <Stat label="Boosts" value={data.guild.boost_count} icon={<Rocket className="h-4 w-4" />} tone="pink" sub={`Niveau ${data.guild.boost_tier}`} />
        <Stat label="Messages (7 j)" value={t.messages.toLocaleString('fr-FR')} icon={<MessageSquare className="h-4 w-4" />} tone="blue" />
        <Stat label="Sanctions (7 j)" value={t.mod_actions} icon={<Gavel className="h-4 w-4" />} tone="amber" />
        <Stat label="Alertes sécurité (7 j)" value={t.security_events} icon={<ShieldAlert className="h-4 w-4" />} tone="red" />
        <Stat label="Tickets ouverts" value={data.open_tickets} icon={<Ticket className="h-4 w-4" />} tone="green" />
        <Stat label="Giveaways actifs" value={data.running_giveaways} icon={<Gift className="h-4 w-4" />} />
        <Stat label="Disponibilité du bot" value={fmtDuration(data.bot.uptime_secs)} icon={<Clock className="h-4 w-4" />} tone="blue" sub={`${data.bot.guilds} serveur(s)`} />
      </div>

      <div className="grid gap-4 xl:grid-cols-3">
        <Card title="Arrivées & départs" description="30 derniers jours" className="xl:col-span-2">
          <div className="h-64">
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={chart}>
                <defs>
                  <linearGradient id="gJoin" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor="#8b5cf6" stopOpacity={0.5} />
                    <stop offset="100%" stopColor="#8b5cf6" stopOpacity={0} />
                  </linearGradient>
                  <linearGradient id="gLeave" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor="#3b82f6" stopOpacity={0.4} />
                    <stop offset="100%" stopColor="#3b82f6" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid stroke="#ffffff10" vertical={false} />
                <XAxis dataKey="day" stroke="#64748b" fontSize={11} tickLine={false} axisLine={false} interval={4} />
                <YAxis stroke="#64748b" fontSize={11} tickLine={false} axisLine={false} allowDecimals={false} width={30} />
                <Tooltip contentStyle={tooltipStyle} />
                <Legend wrapperStyle={{ fontSize: 12 }} />
                <Area type="monotone" dataKey="joins" name="Arrivées" stroke="#8b5cf6" strokeWidth={2} fill="url(#gJoin)" />
                <Area type="monotone" dataKey="leaves" name="Départs" stroke="#3b82f6" strokeWidth={2} fill="url(#gLeave)" />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        </Card>
        <Card title="Modules" description="État des fonctionnalités">
          <div className="grid grid-cols-2 gap-2">
            {Object.entries(MODULE_LABELS).map(([k, label]) => (
              <div key={k} className={cx('flex items-center gap-2 rounded-xl px-3 py-2 text-sm', data.modules[k] ? 'bg-emerald-500/10 text-emerald-200' : 'bg-ink-800 text-slate-500')}>
                {data.modules[k] ? <CheckCircle2 className="h-4 w-4" /> : <XCircle className="h-4 w-4" />}
                {label}
              </div>
            ))}
          </div>
        </Card>
      </div>

      <div className="grid gap-4 xl:grid-cols-3">
        <Card title="Activité" description="Messages et actions par jour" className="xl:col-span-2">
          <div className="h-56">
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={chart}>
                <CartesianGrid stroke="#ffffff10" vertical={false} />
                <XAxis dataKey="day" stroke="#64748b" fontSize={11} tickLine={false} axisLine={false} interval={4} />
                <YAxis stroke="#64748b" fontSize={11} tickLine={false} axisLine={false} allowDecimals={false} width={40} />
                <Tooltip contentStyle={tooltipStyle} cursor={{ fill: '#ffffff08' }} />
                <Legend wrapperStyle={{ fontSize: 12 }} />
                <Bar dataKey="messages" name="Messages" fill="#6366f1" radius={[6, 6, 0, 0]} />
                <Bar dataKey="mod_actions" name="Sanctions" fill="#f59e0b" radius={[6, 6, 0, 0]} />
                <Bar dataKey="security_events" name="Sécurité" fill="#ef4444" radius={[6, 6, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </div>
        </Card>
        <Card
          title="En direct"
          icon={<Radio className="h-4 w-4" />}
          actions={<Badge tone={connected ? 'green' : 'slate'}>{connected ? '● connecté' : 'hors ligne'}</Badge>}
        >
          <div className="max-h-56 space-y-1 overflow-y-auto">
            {[...live.map((e, i) => ({ ...e, id: -i - 1, details: JSON.stringify(e.details) })), ...data.recent_events].slice(0, 25).map((e) => (
              <EventItem key={`${e.id}-${e.created_at}`} event={e} compact />
            ))}
            {live.length === 0 && data.recent_events.length === 0 && <p className="py-6 text-center text-sm text-slate-500">Aucun évènement pour le moment.</p>}
          </div>
        </Card>
      </div>
    </div>
  )
}
