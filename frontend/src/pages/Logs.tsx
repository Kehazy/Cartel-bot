import { ScrollText, Search, Radio, Hash } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { useGuild, useSection } from '../context/GuildContext'
import { ChannelSelect, UserChip } from '../components/pickers'
import { Badge, Button, Card, Empty, ErrorBox, Field, Grid, Input, PageHeader, SaveBar, Select, Spinner, Toggle, cx } from '../components/ui'
import { api, errorMessage, qs } from '../lib/api'
import { fmtDate, fmtRelative, useLiveEvents } from '../lib/hooks'
import type { EventRow, LogCategory } from '../lib/types'

export const CATEGORIES: { id: LogCategory; label: string; tone: 'violet' | 'red' | 'amber' | 'blue' | 'green' | 'slate'; description: string }[] = [
  { id: 'moderation', label: 'Modération', tone: 'amber', description: 'Bans, expulsions, avertissements, purges…' },
  { id: 'security', label: 'Sécurité', tone: 'red', description: 'Spam, phishing, honeypot, anti-nuke, webhooks' },
  { id: 'antiraid', label: 'Anti-raid', tone: 'red', description: 'Raids, comptes suspects, lockdown' },
  { id: 'members', label: 'Arrivées & départs', tone: 'blue', description: 'Arrivées, départs, profils, rôles' },
  { id: 'boosts', label: 'Boosts', tone: 'violet', description: 'Nouveaux boosts' },
  { id: 'giveaways', label: 'Giveaways', tone: 'violet', description: 'Lancements, tirages, relances' },
  { id: 'server', label: 'Modifications du serveur', tone: 'slate', description: 'Salons, rôles, paramètres' },
  { id: 'automations', label: 'Automatisations', tone: 'green', description: 'AutoMod, tickets, niveaux, suggestions' },
  { id: 'errors', label: 'Erreurs du bot', tone: 'red', description: 'Permissions manquantes, échecs d’envoi' },
]

export function EventItem({ event, compact }: { event: EventRow; compact?: boolean }) {
  const cat = CATEGORIES.find((c) => c.id === event.category)
  const details = (() => {
    try {
      return JSON.parse(event.details) as Record<string, unknown>
    } catch {
      return {}
    }
  })()
  const entries = Object.entries(details).filter(([, v]) => v !== null && v !== '' && v !== undefined)
  return (
    <div className={cx('animate-fade-in rounded-xl border border-transparent transition hover:border-white/5 hover:bg-white/[0.02]', compact ? 'px-2 py-1.5' : 'p-3')}>
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <Badge tone={cat?.tone ?? 'slate'}>{cat?.label ?? event.category}</Badge>
        <code className="text-xs text-slate-500">{event.kind}</code>
        <span className="ml-auto text-xs text-slate-500" title={fmtDate(event.created_at)}>
          {fmtRelative(event.created_at)}
        </span>
      </div>
      <p className={cx('mt-1 text-slate-200', compact ? 'text-xs' : 'text-sm')}>{event.message.replace(/<#(\d+)>/g, '#$1').replace(/<@&?(\d+)>/g, '@$1')}</p>
      {!compact && (event.user_id || event.actor_id || entries.length > 0) && (
        <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs text-slate-400">
          {event.user_id && (
            <span className="flex items-center gap-1">
              Cible : <UserChip id={event.user_id} />
            </span>
          )}
          {event.actor_id && (
            <span className="flex items-center gap-1">
              Auteur : <UserChip id={event.actor_id} />
            </span>
          )}
          {entries.map(([k, v]) => (
            <span key={k}>
              <span className="text-slate-500">{k.replace(/_/g, ' ')} :</span> {String(typeof v === 'object' ? JSON.stringify(v) : v).replace(/<#(\d+)>/g, '#$1').replace(/<@&?(\d+)>/g, '@$1').replace(/<t:(\d+):\w>/g, (_, t) => fmtDate(Number(t)))}
            </span>
          ))}
        </div>
      )}
    </div>
  )
}

function LogChannels() {
  const { draft, update, dirty, saving, save, reset } = useSection('logs')
  const mu = useSection('member_updates')
  if (!draft || !mu.draft) return null
  return (
    <>
      <Card title="Salons de journalisation" description="Chaque catégorie peut être envoyée dans un salon Discord différent. Tous les évènements restent enregistrés dans le panel." icon={<Hash className="h-4 w-4" />}>
        <Grid cols={3}>
          {CATEGORIES.map((c) => (
            <Field key={c.id} label={c.label} hint={c.description}>
              <ChannelSelect value={draft[c.id]} onChange={(v) => update((d) => ({ ...d, [c.id]: v }))} />
            </Field>
          ))}
        </Grid>
      </Card>
      <Card title="Modifications de profil" description="Évènements de profil enregistrés dans la catégorie « Arrivées & départs ».">
        <Grid cols={4}>
          <Toggle checked={mu.draft.nicknames} onChange={(v) => mu.update((d) => ({ ...d, nicknames: v }))} label="Pseudos" />
          <Toggle checked={mu.draft.roles} onChange={(v) => mu.update((d) => ({ ...d, roles: v }))} label="Rôles" />
          <Toggle checked={mu.draft.usernames} onChange={(v) => mu.update((d) => ({ ...d, usernames: v }))} label="Noms d'utilisateur" />
          <Toggle checked={mu.draft.avatars} onChange={(v) => mu.update((d) => ({ ...d, avatars: v }))} label="Avatars" />
        </Grid>
      </Card>
      <SaveBar
        dirty={dirty || mu.dirty}
        saving={saving || mu.saving}
        onSave={() => {
          if (dirty) save()
          if (mu.dirty) mu.save()
        }}
        onReset={() => {
          reset()
          mu.reset()
        }}
      />
    </>
  )
}

export default function LogsPage() {
  const { guildId } = useGuild()
  const [category, setCategory] = useState('')
  const [search, setSearch] = useState('')
  const [user, setUser] = useState('')
  const [rows, setRows] = useState<EventRow[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [more, setMore] = useState(true)
  const [liveMode, setLiveMode] = useState(true)

  const load = useCallback(
    async (before?: number) => {
      try {
        const data = await api.get<EventRow[]>(`/guilds/${guildId}/logs${qs({ category, search, user: user.trim(), before, limit: 50 })}`)
        setRows((r) => (before && r ? [...r, ...data] : data))
        setMore(data.length === 50)
        setError(null)
      } catch (e) {
        setError(errorMessage(e))
      }
    },
    [guildId, category, search, user],
  )

  useEffect(() => {
    const t = setTimeout(() => load(), 250)
    return () => clearTimeout(t)
  }, [load])

  const connected = useLiveEvents(guildId, (e) => {
    if (!liveMode || (category && e.category !== category)) return
    setRows((r) => [{ ...e, id: Date.now(), details: JSON.stringify(e.details) }, ...(r ?? [])])
  })

  return (
    <div className="space-y-6">
      <PageHeader
        title="Journaux"
        description="Historique complet des évènements du serveur"
        icon={<ScrollText className="h-6 w-6" />}
        actions={<Badge tone={connected ? 'green' : 'slate'}>{connected ? '● Temps réel' : 'Hors ligne'}</Badge>}
      />
      <Card>
        <div className="mb-4 grid gap-3 md:grid-cols-4">
          <Select value={category} onChange={setCategory} options={[{ value: '', label: 'Toutes les catégories' }, ...CATEGORIES.map((c) => ({ value: c.id, label: c.label }))]} />
          <div className="relative md:col-span-2">
            <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500" />
            <Input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Rechercher dans les messages…" className="pl-9" />
          </div>
          <Input value={user} onChange={(e) => setUser(e.target.value.replace(/\D/g, ''))} placeholder="ID utilisateur" />
        </div>
        <div className="mb-3 flex items-center justify-between">
          <Toggle checked={liveMode} onChange={setLiveMode} label={<span className="flex items-center gap-2"><Radio className="h-4 w-4" /> Ajouter les nouveaux évènements en direct</span>} />
        </div>
        {error ? (
          <ErrorBox message={error} onRetry={() => load()} />
        ) : !rows ? (
          <Spinner />
        ) : rows.length === 0 ? (
          <Empty icon={<ScrollText className="h-6 w-6" />} title="Aucun évènement">Les évènements apparaîtront ici dès que le bot sera actif sur le serveur.</Empty>
        ) : (
          <div className="divide-y divide-white/5">
            {rows.map((r) => (
              <EventItem key={r.id} event={r} />
            ))}
            {more && (
              <div className="pt-4 text-center">
                <Button variant="secondary" onClick={() => load(rows[rows.length - 1]?.id)}>
                  Charger plus
                </Button>
              </div>
            )}
          </div>
        )}
      </Card>
      <LogChannels />
    </div>
  )
}
