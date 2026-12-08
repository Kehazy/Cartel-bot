import { Hash, Volume2, Mic, Folder, Megaphone, MessagesSquare, KeyRound, Search, Plus, Trash2, Check, X, Slash, Lock, EyeOff, Globe, Users, Shield } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { useGuild } from '../context/GuildContext'
import { RoleSelect, UserChip, UserSearch } from '../components/pickers'
import { Badge, Button, Card, Confirm, Empty, ErrorBox, Input, PageHeader, Spinner, cx } from '../components/ui'
import { api } from '../lib/api'
import { useAction, useApi } from '../lib/hooks'
import type { Channel, ChannelPermissions } from '../lib/types'

// ------------------------------------------------------------------ définition des permissions

type Perm = { bit: number; label: string; hint?: string }
const b = (n: number) => 1n << BigInt(n)

const GENERAL: Perm[] = [
  { bit: 10, label: 'Voir le salon', hint: 'Sans elle, le salon est invisible' },
  { bit: 4, label: 'Gérer le salon' },
  { bit: 28, label: 'Gérer les permissions' },
  { bit: 29, label: 'Gérer les webhooks' },
  { bit: 0, label: 'Créer une invitation' },
]
const TEXT: Perm[] = [
  { bit: 11, label: 'Envoyer des messages' },
  { bit: 38, label: 'Envoyer des messages dans les fils' },
  { bit: 35, label: 'Créer des fils publics' },
  { bit: 36, label: 'Créer des fils privés' },
  { bit: 14, label: 'Intégrer des liens' },
  { bit: 15, label: 'Joindre des fichiers' },
  { bit: 6, label: 'Ajouter des réactions' },
  { bit: 18, label: 'Utiliser des émojis externes' },
  { bit: 37, label: 'Utiliser des autocollants externes' },
  { bit: 17, label: 'Mentionner @everyone et tous les rôles' },
  { bit: 13, label: 'Gérer les messages' },
  { bit: 34, label: 'Gérer les fils' },
  { bit: 16, label: "Voir l'historique des messages" },
  { bit: 12, label: 'Envoyer des messages TTS' },
  { bit: 31, label: 'Utiliser les commandes d’application' },
  { bit: 46, label: 'Envoyer des messages vocaux' },
  { bit: 49, label: 'Créer des sondages' },
]
const VOICE: Perm[] = [
  { bit: 20, label: 'Se connecter' },
  { bit: 21, label: 'Parler' },
  { bit: 9, label: 'Vidéo / partage d’écran' },
  { bit: 25, label: 'Utiliser la détection de voix', hint: 'Sinon : appuyer pour parler obligatoire' },
  { bit: 8, label: 'Voix prioritaire' },
  { bit: 39, label: 'Utiliser les activités' },
  { bit: 42, label: 'Utiliser le soundboard' },
  { bit: 45, label: 'Utiliser des sons externes' },
  { bit: 22, label: 'Rendre muets des membres' },
  { bit: 23, label: 'Mettre en sourdine des membres' },
  { bit: 24, label: 'Déplacer des membres' },
  { bit: 33, label: 'Gérer les évènements' },
]
const STAGE: Perm[] = [
  { bit: 20, label: 'Se connecter' },
  { bit: 32, label: 'Demander la parole' },
  { bit: 9, label: 'Vidéo / partage d’écran' },
  { bit: 22, label: 'Rendre muets des membres', hint: 'Modérateur de la conférence' },
  { bit: 24, label: 'Déplacer des membres', hint: 'Modérateur de la conférence' },
  { bit: 33, label: 'Gérer les évènements' },
]

function groupsFor(kind: string): { title: string; perms: Perm[] }[] {
  const g = [{ title: 'Général', perms: GENERAL }]
  if (kind === 'voice') return [...g, { title: 'Salon vocal', perms: VOICE }, { title: 'Discussion du salon vocal', perms: TEXT }]
  if (kind === 'stage') return [...g, { title: 'Conférence', perms: STAGE }, { title: 'Discussion de la conférence', perms: TEXT }]
  if (kind === 'category') return [...g, { title: 'Salons textuels', perms: TEXT }, { title: 'Salons vocaux', perms: VOICE }, { title: 'Conférences', perms: STAGE.filter((p) => p.bit === 32) }]
  return [...g, { title: 'Salon textuel', perms: TEXT }]
}

const KIND_META: Record<string, { label: string; icon: typeof Hash }> = {
  text: { label: 'Textuel', icon: Hash },
  news: { label: 'Annonces', icon: Megaphone },
  voice: { label: 'Vocal', icon: Volume2 },
  stage: { label: 'Conférence', icon: Mic },
  forum: { label: 'Forum', icon: MessagesSquare },
  category: { label: 'Catégorie', icon: Folder },
  other: { label: 'Autre', icon: Hash },
}

type Draft = { type: 'role' | 'member'; id: string; allow: bigint; deny: bigint }
const key = (o: { type: string; id: string }) => `${o.type}:${o.id}`

// ------------------------------------------------------------------ arborescence des salons

function ChannelTree({ selected, onSelect }: { selected: string | null; onSelect: (id: string) => void }) {
  const { meta } = useGuild()
  const [q, setQ] = useState('')
  const tree = useMemo(() => {
    const all = (meta?.channels ?? []).filter((c) => c.kind !== 'other')
    const match = (c: Channel) => !q || c.name.toLowerCase().includes(q.toLowerCase())
    const byPos = (a: Channel, b2: Channel) => a.position - b2.position
    const children = (pid: string | null) => all.filter((c) => c.kind !== 'category' && c.parent_id === pid).sort((a, b2) => Number(a.kind === 'voice' || a.kind === 'stage') - Number(b2.kind === 'voice' || b2.kind === 'stage') || byPos(a, b2))
    const cats = all.filter((c) => c.kind === 'category').sort(byPos)
    return [{ cat: null as Channel | null, items: children(null).filter(match) }, ...cats.map((c) => ({ cat: c, items: children(c.id).filter(match) }))].filter((g) => !q || g.items.length > 0 || (g.cat && match(g.cat)))
  }, [meta, q])

  const item = (c: Channel, indent: boolean) => {
    const Icon = KIND_META[c.kind]?.icon ?? Hash
    return (
      <button
        key={c.id}
        onClick={() => onSelect(c.id)}
        className={cx('flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm transition', indent && 'pl-5', selected === c.id ? 'bg-violet-500/20 text-white' : 'text-slate-400 hover:bg-white/5 hover:text-slate-200')}
      >
        <Icon className="h-4 w-4 shrink-0" />
        <span className="truncate">{c.name}</span>
      </button>
    )
  }

  return (
    <Card className="lg:sticky lg:top-4 lg:max-h-[calc(100vh-2rem)] lg:overflow-hidden">
      <div className="relative mb-3">
        <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500" />
        <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Rechercher un salon…" className="pl-9" />
      </div>
      <div className="space-y-2 overflow-y-auto pr-1 lg:max-h-[calc(100vh-9rem)]">
        {tree.map((g) => (
          <div key={g.cat?.id ?? 'root'}>
            {g.cat && (
              <button onClick={() => onSelect(g.cat!.id)} className={cx('flex w-full items-center gap-1.5 rounded-lg px-2 py-1 text-left text-xs font-semibold uppercase tracking-wide transition', selected === g.cat.id ? 'bg-violet-500/20 text-white' : 'text-slate-500 hover:text-slate-300')}>
                <Folder className="h-3.5 w-3.5" /> <span className="truncate">{g.cat.name}</span>
              </button>
            )}
            {g.items.map((c) => item(c, !!g.cat))}
          </div>
        ))}
      </div>
    </Card>
  )
}

// ------------------------------------------------------------------ éditeur

function TriState({ state, onChange }: { state: 'allow' | 'neutral' | 'deny'; onChange: (s: 'allow' | 'neutral' | 'deny') => void }) {
  const btn = (s: 'allow' | 'neutral' | 'deny', Icon: typeof Check, active: string, title: string) => (
    <button type="button" title={title} onClick={() => onChange(s)} className={cx('flex h-7 w-8 items-center justify-center transition', state === s ? active : 'text-slate-500 hover:bg-white/5')}>
      <Icon className="h-4 w-4" />
    </button>
  )
  return (
    <div className="flex shrink-0 overflow-hidden rounded-lg border border-white/10">
      {btn('deny', X, 'bg-red-500/80 text-white', 'Refuser')}
      {btn('neutral', Slash, 'bg-ink-600 text-slate-200', 'Hériter')}
      {btn('allow', Check, 'bg-emerald-500/80 text-white', 'Autoriser')}
    </div>
  )
}

function Editor({ channelId }: { channelId: string }) {
  const { guildId, meta } = useGuild()
  const { data, error, loading, reload } = useApi<ChannelPermissions>(`/guilds/${guildId}/channels/${channelId}/permissions`)
  const [drafts, setDrafts] = useState<Draft[]>([])
  const [current, setCurrent] = useState<string>(`role:${guildId}`)
  const [adding, setAdding] = useState<'role' | 'member' | null>(null)
  const [removing, setRemoving] = useState<Draft | null>(null)
  const { busy, run } = useAction()

  // Synchronise les brouillons avec l'état réel du salon.
  const load = (d: ChannelPermissions) => {
    const list: Draft[] = d.overwrites.map((o) => ({ type: o.type, id: o.id, allow: BigInt(o.allow), deny: BigInt(o.deny) }))
    if (!list.some((o) => o.type === 'role' && o.id === guildId)) list.unshift({ type: 'role', id: guildId, allow: 0n, deny: 0n })
    setDrafts(list)
  }
  useEffect(() => {
    if (data) load(data)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data])
  useEffect(() => setCurrent(`role:${guildId}`), [channelId, guildId])

  const roles = meta?.roles ?? []
  const roleName = (id: string) => (id === guildId ? '@everyone' : (roles.find((r) => r.id === id)?.name ?? `Rôle ${id}`))
  const roleColor = (id: string) => roles.find((r) => r.id === id)?.color
  const sorted = [...drafts].sort((a, c) => {
    if (a.type !== c.type) return a.type === 'role' ? -1 : 1
    if (a.id === guildId) return -1
    if (c.id === guildId) return 1
    return (roles.find((r) => r.id === c.id)?.position ?? 0) - (roles.find((r) => r.id === a.id)?.position ?? 0)
  })
  const cur = drafts.find((d) => key(d) === current) ?? drafts[0]
  const original = data?.overwrites.find((o) => cur && key(o) === key(cur))
  const dirty = !!cur && (original ? BigInt(original.allow) !== cur.allow || BigInt(original.deny) !== cur.deny : cur.allow !== 0n || cur.deny !== 0n)

  if (error) return <ErrorBox message={error} onRetry={reload} />
  if (loading && !data) return <Spinner />
  if (!data || !cur) return null
  const KindIcon = KIND_META[data.kind]?.icon ?? Hash

  const setPerm = (bit: number, s: 'allow' | 'neutral' | 'deny') =>
    setDrafts((ds) => ds.map((d) => (key(d) !== key(cur) ? d : { ...d, allow: s === 'allow' ? d.allow | b(bit) : d.allow & ~b(bit), deny: s === 'deny' ? d.deny | b(bit) : d.deny & ~b(bit) })))
  const stateOf = (bit: number) => (cur.allow & b(bit) ? 'allow' : cur.deny & b(bit) ? 'deny' : 'neutral')

  const save = async (d: Draft) => {
    const r = await run(() => api.put<ChannelPermissions>(`/guilds/${guildId}/channels/${channelId}/permissions/${d.type}/${d.id}`, { allow: d.allow.toString(), deny: d.deny.toString() }), 'Permissions enregistrées')
    if (r) load(r)
  }
  const isVoice = data.kind === 'voice' || data.kind === 'stage'
  // Préréglages rapides appliqués à @everyone.
  const preset = async (kind: 'private' | 'readonly' | 'public') => {
    const ev = drafts.find((d) => d.type === 'role' && d.id === guildId) ?? { type: 'role' as const, id: guildId, allow: 0n, deny: 0n }
    let { allow, deny } = ev
    const write = isVoice ? [b(21), b(9)] : [b(11), b(6), b(35), b(36), b(38)]
    if (kind === 'private') {
      deny |= b(10)
      allow &= ~b(10)
    } else if (kind === 'readonly') {
      deny &= ~b(10)
      for (const w of write) {
        deny |= w
        allow &= ~w
      }
    } else {
      deny &= ~b(10)
      for (const w of write) deny &= ~w
    }
    await save({ ...ev, allow, deny })
    setCurrent(`role:${guildId}`)
  }

  return (
    <div className="space-y-4">
      <Card>
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-violet-500/15 text-violet-300"><KindIcon className="h-5 w-5" /></div>
          <div className="min-w-0 flex-1">
            <p className="truncate text-lg font-semibold text-white">{data.name}</p>
            <p className="text-xs text-slate-500">{KIND_META[data.kind]?.label ?? data.kind}{data.kind === 'category' ? ' — les salons synchronisés héritent de ces permissions' : ''}</p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button variant="secondary" busy={busy} icon={<EyeOff className="h-4 w-4" />} onClick={() => preset('private')} title="@everyone ne voit plus ce salon">Privé</Button>
            <Button variant="secondary" busy={busy} icon={<Lock className="h-4 w-4" />} onClick={() => preset('readonly')} title={isVoice ? '@everyone peut écouter mais pas parler' : '@everyone peut lire mais pas écrire'}>{isVoice ? 'Écoute seule' : 'Lecture seule'}</Button>
            <Button variant="secondary" busy={busy} icon={<Globe className="h-4 w-4" />} onClick={() => preset('public')} title="Retire les restrictions de @everyone">Public</Button>
          </div>
        </div>
      </Card>

      <div className="grid gap-4 xl:grid-cols-[16rem_1fr]">
        <Card title="Rôles & membres" icon={<Users className="h-4 w-4" />}>
          <div className="space-y-1">
            {sorted.map((d) => (
              <button key={key(d)} onClick={() => setCurrent(key(d))} className={cx('flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm transition', key(d) === key(cur) ? 'bg-violet-500/20 text-white' : 'text-slate-300 hover:bg-white/5')}>
                {d.type === 'role' ? (
                  <>
                    <Shield className="h-3.5 w-3.5 shrink-0" style={{ color: roleColor(d.id) && roleColor(d.id) !== '#000000' ? roleColor(d.id) : undefined }} />
                    <span className="truncate">{roleName(d.id)}</span>
                  </>
                ) : (
                  <UserChip id={d.id} />
                )}
              </button>
            ))}
          </div>
          <div className="mt-3 space-y-2 border-t border-white/5 pt-3">
            {adding === 'role' && <RoleSelect value={null} placeholder="Choisir un rôle" onChange={(v) => { if (v) { if (!drafts.some((d) => d.type === 'role' && d.id === v)) setDrafts((ds) => [...ds, { type: 'role', id: v, allow: 0n, deny: 0n }]); setCurrent(`role:${v}`) } setAdding(null) }} />}
            {adding === 'member' && <UserSearch onSelect={(u) => { if (!drafts.some((d) => d.type === 'member' && d.id === u.id)) setDrafts((ds) => [...ds, { type: 'member', id: u.id, allow: 0n, deny: 0n }]); setCurrent(`member:${u.id}`); setAdding(null) }} />}
            {!adding && (
              <div className="grid grid-cols-2 gap-2">
                <Button variant="ghost" icon={<Plus className="h-4 w-4" />} onClick={() => setAdding('role')}>Rôle</Button>
                <Button variant="ghost" icon={<Plus className="h-4 w-4" />} onClick={() => setAdding('member')}>Membre</Button>
              </div>
            )}
          </div>
        </Card>

        <Card
          title={cur.type === 'role' ? roleName(cur.id) : 'Membre'}
          icon={<KeyRound className="h-4 w-4" />}
          description={cur.type === 'member' ? undefined : cur.id === guildId ? 'S’applique à tous les membres du serveur.' : undefined}
          actions={
            <div className="flex items-center gap-2">
              {cur.type === 'member' && <UserChip id={cur.id} />}
              {dirty && <Badge tone="amber">Non enregistré</Badge>}
              {original && <Button variant="ghost" onClick={() => setRemoving(cur)} aria-label="Retirer"><Trash2 className="h-4 w-4" /></Button>}
            </div>
          }
        >
          <div className="space-y-5">
            {groupsFor(data.kind).map((g) => (
              <div key={g.title}>
                <p className="mb-1 text-xs font-semibold uppercase tracking-wide text-slate-500">{g.title}</p>
                <div className="divide-y divide-white/5">
                  {g.perms.map((p) => (
                    <div key={`${g.title}-${p.bit}`} className="flex items-center justify-between gap-3 py-2">
                      <div className="min-w-0">
                        <p className="text-sm text-slate-200">{p.label}</p>
                        {p.hint && <p className="text-xs text-slate-500">{p.hint}</p>}
                      </div>
                      <TriState state={stateOf(p.bit)} onChange={(s) => setPerm(p.bit, s)} />
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
          <div className="mt-4 flex justify-end gap-2 border-t border-white/5 pt-4">
            <Button variant="ghost" disabled={!dirty} onClick={() => load(data)}>Annuler</Button>
            <Button busy={busy} disabled={!dirty} onClick={() => save(cur)}>Enregistrer</Button>
          </div>
        </Card>
      </div>

      <Confirm
        open={!!removing}
        onClose={() => setRemoving(null)}
        busy={busy}
        title="Retirer ces permissions spécifiques ?"
        message="Ce rôle ou membre reprendra les permissions par défaut (serveur ou catégorie)."
        confirmLabel="Retirer"
        onConfirm={async () => {
          const r = await run(() => api.del<ChannelPermissions>(`/guilds/${guildId}/channels/${channelId}/permissions/${removing!.type}/${removing!.id}`), 'Permissions retirées')
          if (r) load(r)
          setRemoving(null)
          setCurrent(`role:${guildId}`)
        }}
      />
    </div>
  )
}

export default function ChannelsPage() {
  const [selected, setSelected] = useState<string | null>(null)
  return (
    <div className="space-y-6">
      <PageHeader title="Salons & permissions" description="Permissions des salons textuels, vocaux, conférences et catégories" icon={<KeyRound className="h-6 w-6" />} />
      <div className="grid gap-4 lg:grid-cols-[18rem_1fr]">
        <ChannelTree selected={selected} onSelect={setSelected} />
        {selected ? <Editor key={selected} channelId={selected} /> : <Card><Empty icon={<Hash className="h-6 w-6" />} title="Choisissez un salon">Sélectionnez un salon, un vocal, une conférence ou une catégorie pour modifier ses permissions.</Empty></Card>}
      </div>
    </div>
  )
}
