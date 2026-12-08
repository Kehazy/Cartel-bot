import { Hash, Folder, Volume2, Search, X, AtSign, Megaphone } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { useGuild } from '../context/GuildContext'
import { api } from '../lib/api'
import { useUsers } from '../lib/hooks'
import type { Channel, UserInfo } from '../lib/types'
import { cx, Input, Select } from './ui'

type Kind = Channel['kind']

function channelIcon(kind: Kind) {
  if (kind === 'category') return <Folder className="h-3.5 w-3.5" />
  if (kind === 'voice' || kind === 'stage') return <Volume2 className="h-3.5 w-3.5" />
  if (kind === 'news') return <Megaphone className="h-3.5 w-3.5" />
  return <Hash className="h-3.5 w-3.5" />
}

export function ChannelSelect({ value, onChange, kinds = ['text', 'news'], placeholder = 'Aucun salon' }: {
  value: string | null
  onChange: (v: string | null) => void
  kinds?: Kind[]
  placeholder?: string
}) {
  const { meta } = useGuild()
  const options = useMemo(() => {
    const list = (meta?.channels ?? []).filter((c) => kinds.includes(c.kind))
    return [{ value: '', label: `— ${placeholder} —` }, ...list.map((c) => ({ value: c.id, label: `${c.kind === 'category' ? '📁' : c.kind === 'voice' ? '🔊' : '#'} ${c.name}` }))]
  }, [meta, kinds, placeholder])
  return <Select value={value ?? ''} onChange={(v) => onChange(v || null)} options={options} />
}

export function RoleSelect({ value, onChange, placeholder = 'Aucun rôle' }: { value: string | null; onChange: (v: string | null) => void; placeholder?: string }) {
  const { meta } = useGuild()
  const options = useMemo(
    () => [{ value: '', label: `— ${placeholder} —` }, ...(meta?.roles ?? []).filter((r) => !r.managed).map((r) => ({ value: r.id, label: `@${r.name}` }))],
    [meta, placeholder],
  )
  const role = meta?.roles.find((r) => r.id === value)
  return (
    <div className="space-y-1">
      <Select value={value ?? ''} onChange={(v) => onChange(v || null)} options={options} />
      {role && meta && role.position >= meta.bot_top_role_position && (
        <p className="text-xs text-amber-300">⚠️ Ce rôle est au-dessus du rôle du Cartel : le bot ne pourra pas l'attribuer.</p>
      )}
    </div>
  )
}

function Chip({ label, color, icon, onRemove }: { label: string; color?: string; icon?: React.ReactNode; onRemove: () => void }) {
  return (
    <span className="inline-flex items-center gap-1.5 rounded-lg border border-white/5 bg-ink-700 px-2 py-1 text-xs text-slate-200">
      {color && <span className="h-2 w-2 rounded-full" style={{ background: color === '#000000' ? '#99aab5' : color }} />}
      {icon}
      {label}
      <button type="button" onClick={onRemove} className="text-slate-400 hover:text-red-300" aria-label={`Retirer ${label}`}>
        <X className="h-3 w-3" />
      </button>
    </span>
  )
}

export function RoleMultiSelect({ value, onChange, max = 25 }: { value: string[]; onChange: (v: string[]) => void; max?: number }) {
  const { meta } = useGuild()
  const roles = meta?.roles.filter((r) => !r.managed) ?? []
  const available = roles.filter((r) => !value.includes(r.id))
  return (
    <div className="space-y-2">
      <Select
        value=""
        onChange={(v) => v && value.length < max && onChange([...value, v])}
        options={[{ value: '', label: '+ Ajouter un rôle…' }, ...available.map((r) => ({ value: r.id, label: `@${r.name}` }))]}
      />
      {value.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {value.map((id) => {
            const r = meta?.roles.find((x) => x.id === id)
            return <Chip key={id} label={r ? `@${r.name}` : `Rôle supprimé (${id})`} color={r?.color} onRemove={() => onChange(value.filter((x) => x !== id))} />
          })}
        </div>
      )}
    </div>
  )
}

export function ChannelMultiSelect({ value, onChange, kinds = ['text', 'news'], max = 25 }: { value: string[]; onChange: (v: string[]) => void; kinds?: Kind[]; max?: number }) {
  const { meta } = useGuild()
  const channels = (meta?.channels ?? []).filter((c) => kinds.includes(c.kind))
  const available = channels.filter((c) => !value.includes(c.id))
  return (
    <div className="space-y-2">
      <Select
        value=""
        onChange={(v) => v && value.length < max && onChange([...value, v])}
        options={[{ value: '', label: '+ Ajouter un salon…' }, ...available.map((c) => ({ value: c.id, label: `# ${c.name}` }))]}
      />
      {value.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {value.map((id) => {
            const c = meta?.channels.find((x) => x.id === id)
            return <Chip key={id} label={c ? c.name : `Salon supprimé (${id})`} icon={channelIcon(c?.kind ?? 'text')} onRemove={() => onChange(value.filter((x) => x !== id))} />
          })}
        </div>
      )}
    </div>
  )
}

export function UserChip({ id, size = 'sm' }: { id: string | null | undefined; size?: 'sm' | 'md' }) {
  const { guildId } = useGuild()
  const get = useUsers(guildId, [id])
  if (!id) return <span className="text-slate-500">—</span>
  const u = get(id)
  return (
    <span className="inline-flex min-w-0 items-center gap-2">
      <img src={u?.avatar ?? `https://cdn.discordapp.com/embed/avatars/0.png`} alt="" className={cx('shrink-0 rounded-full', size === 'sm' ? 'h-5 w-5' : 'h-8 w-8')} loading="lazy" />
      <span className="min-w-0 truncate">
        <span className="text-slate-200">{u?.display_name ?? id}</span>
        {u && size === 'md' && <span className="block truncate text-xs text-slate-500">@{u.username} · {id}</span>}
      </span>
    </span>
  )
}

/** Recherche d'un membre (nom ou ID). */
export function UserSearch({ onSelect, placeholder = 'Rechercher un membre (nom ou ID)…' }: { onSelect: (u: UserInfo) => void; placeholder?: string }) {
  const { guildId } = useGuild()
  const [q, setQ] = useState('')
  const [results, setResults] = useState<UserInfo[]>([])
  const [open, setOpen] = useState(false)
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null)

  useEffect(() => {
    if (timer.current) clearTimeout(timer.current)
    if (!q.trim()) {
      setResults([])
      return
    }
    timer.current = setTimeout(async () => {
      try {
        setResults(await api.get<UserInfo[]>(`/guilds/${guildId}/members/search?q=${encodeURIComponent(q.trim())}`))
        setOpen(true)
      } catch {
        setResults([])
      }
    }, 300)
  }, [q, guildId])

  return (
    <div className="relative">
      <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500" />
      <Input value={q} onChange={(e) => setQ(e.target.value)} onFocus={() => results.length && setOpen(true)} onBlur={() => setTimeout(() => setOpen(false), 150)} placeholder={placeholder} className="pl-9" />
      {open && results.length > 0 && (
        <div className="absolute z-30 mt-1 w-full overflow-hidden rounded-xl border border-white/10 bg-ink-850 shadow-2xl">
          {results.map((u) => (
            <button
              key={u.id}
              type="button"
              onMouseDown={() => {
                onSelect(u)
                setQ('')
                setOpen(false)
              }}
              className="flex w-full items-center gap-3 px-3 py-2 text-left text-sm hover:bg-violet-500/10"
            >
              <img src={u.avatar} alt="" className="h-7 w-7 rounded-full" />
              <span>
                <span className="block text-slate-100">{u.display_name}</span>
                <span className="block text-xs text-slate-500">@{u.username} · {u.id}</span>
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  )
}

/** Liste d'utilisateurs (liste blanche / noire) : recherche + saisie d'ID. */
export function UserListEditor({ value, onChange, max = 1000 }: { value: string[]; onChange: (v: string[]) => void; max?: number }) {
  const [manual, setManual] = useState('')
  const add = (id: string) => {
    if (/^\d{15,20}$/.test(id) && !value.includes(id) && value.length < max) onChange([...value, id])
  }
  return (
    <div className="space-y-2">
      <UserSearch onSelect={(u) => add(u.id)} />
      <div className="flex gap-2">
        <Input value={manual} onChange={(e) => setManual(e.target.value.replace(/\D/g, ''))} placeholder="…ou coller un ID utilisateur" onKeyDown={(e) => e.key === 'Enter' && (add(manual), setManual(''))} />
      </div>
      {value.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {value.map((id) => (
            <span key={id} className="inline-flex items-center gap-1.5 rounded-lg border border-white/5 bg-ink-700 px-2 py-1 text-xs">
              <AtSign className="h-3 w-3 text-slate-400" />
              <UserChip id={id} />
              <button type="button" onClick={() => onChange(value.filter((x) => x !== id))} className="text-slate-400 hover:text-red-300" aria-label="Retirer">
                <X className="h-3 w-3" />
              </button>
            </span>
          ))}
        </div>
      )}
    </div>
  )
}

export function ChannelName({ id }: { id: string | null | undefined }) {
  const { meta } = useGuild()
  if (!id) return <span className="text-slate-500">—</span>
  const c = meta?.channels.find((x) => x.id === id)
  return (
    <span className="inline-flex items-center gap-1 text-slate-300">
      {channelIcon(c?.kind ?? 'text')}
      {c?.name ?? id}
    </span>
  )
}

export function RoleName({ id }: { id: string | null | undefined }) {
  const { meta } = useGuild()
  if (!id) return <span className="text-slate-500">—</span>
  const r = meta?.roles.find((x) => x.id === id)
  return <span style={{ color: r && r.color !== '#000000' ? r.color : undefined }}>@{r?.name ?? id}</span>
}
