import {
  LayoutDashboard,
  Shield,
  Gavel,
  Gift,
  Rocket,
  DoorOpen,
  Bot,
  Ticket,
  ScrollText,
  Workflow,
  Settings,
  KeyRound,
  Lightbulb,
  LogOut,
  ChevronsUpDown,
  Menu,
  X,
} from 'lucide-react'
import { type ReactNode, useState } from 'react'
import { Link, NavLink, useNavigate } from 'react-router-dom'
import { useGuild } from '../context/GuildContext'
import { api } from '../lib/api'
import { useApi } from '../lib/hooks'
import type { GuildSummary, Me } from '../lib/types'
import { cx, Spinner, ErrorBox } from './ui'

export const NAV = [
  { to: 'overview', label: 'Vue d’ensemble', icon: LayoutDashboard },
  { to: 'advice', label: 'Paramètres conseillés', icon: Lightbulb },
  { to: 'security', label: 'Sécurité', icon: Shield },
  { to: 'moderation', label: 'Modération', icon: Gavel },
  { to: 'channels', label: 'Salons & permissions', icon: KeyRound },
  { to: 'giveaways', label: 'Giveaways', icon: Gift },
  { to: 'boosters', label: 'Boosters', icon: Rocket },
  { to: 'welcome', label: 'Bienvenue', icon: DoorOpen },
  { to: 'automod', label: 'AutoMod', icon: Bot },
  { to: 'tickets', label: 'Tickets', icon: Ticket },
  { to: 'logs', label: 'Journaux', icon: ScrollText },
  { to: 'automations', label: 'Automatisations', icon: Workflow },
  { to: 'settings', label: 'Paramètres', icon: Settings },
]

export function Logo() {
  return (
    <Link to="/" className="flex items-center gap-2.5">
      <img src="/favicon.svg" alt="" className="h-9 w-9 rounded-xl shadow-lg shadow-violet-900/50" />
      <span className="text-lg font-extrabold tracking-wider">
        <span className="text-gradient">LE CARTEL</span>
      </span>
    </Link>
  )
}

function GuildSwitcher() {
  const { guildId } = useGuild()
  const { data } = useApi<GuildSummary[]>('/guilds')
  const [open, setOpen] = useState(false)
  const navigate = useNavigate()
  const current = data?.find((g) => g.id === guildId)
  return (
    <div className="relative">
      <button onClick={() => setOpen((o) => !o)} className="flex w-full items-center gap-3 rounded-xl border border-white/5 bg-ink-800/80 p-2.5 text-left transition hover:border-violet-500/40">
        <GuildIcon guild={current} />
        <span className="min-w-0 flex-1 truncate text-sm font-medium text-slate-100">{current?.name ?? 'Serveur'}</span>
        <ChevronsUpDown className="h-4 w-4 text-slate-400" />
      </button>
      {open && (
        <div className="animate-fade-in absolute z-40 mt-2 max-h-80 w-full overflow-y-auto rounded-xl border border-white/10 bg-ink-850 p-1 shadow-2xl">
          {data
            ?.filter((g) => g.bot_present)
            .map((g) => (
              <button
                key={g.id}
                onClick={() => {
                  setOpen(false)
                  navigate(`/guild/${g.id}/overview`)
                }}
                className={cx('flex w-full items-center gap-3 rounded-lg p-2 text-left text-sm hover:bg-violet-500/10', g.id === guildId && 'bg-violet-500/15')}
              >
                <GuildIcon guild={g} />
                <span className="truncate">{g.name}</span>
              </button>
            ))}
          <Link to="/" onClick={() => setOpen(false)} className="mt-1 block rounded-lg p-2 text-center text-xs text-violet-300 hover:bg-violet-500/10">
            Tous les serveurs
          </Link>
        </div>
      )}
    </div>
  )
}

export function GuildIcon({ guild, size = 'sm' }: { guild?: { name: string; icon: string | null }; size?: 'sm' | 'lg' }) {
  const cls = size === 'sm' ? 'h-8 w-8 text-xs' : 'h-16 w-16 text-xl'
  if (guild?.icon) return <img src={guild.icon} alt="" className={cx('shrink-0 rounded-xl', cls)} />
  const initials = (guild?.name ?? '?').split(/\s+/).map((w) => w[0]).join('').slice(0, 3)
  return <div className={cx('flex shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-violet-600 to-blue-600 font-bold text-white', cls)}>{initials}</div>
}

export function UserMenu({ me }: { me: Me }) {
  const logout = async () => {
    await api.post('/auth/logout').catch(() => undefined)
    window.location.href = '/login'
  }
  return (
    <div className="flex items-center gap-3 rounded-xl border border-white/5 bg-ink-800/60 p-2.5">
      <img src={me.avatar} alt="" className="h-8 w-8 rounded-full" />
      <span className="min-w-0 flex-1 truncate text-sm text-slate-200">{me.username}</span>
      <button onClick={logout} title="Déconnexion" className="rounded-lg p-1.5 text-slate-400 transition hover:bg-red-500/10 hover:text-red-300">
        <LogOut className="h-4 w-4" />
      </button>
    </div>
  )
}

export function GuildLayout({ me, children }: { me: Me; children: ReactNode }) {
  const { guildId, meta, config, error, reload } = useGuild()
  const [mobile, setMobile] = useState(false)
  const sidebar = (
    <aside className="flex h-full w-64 flex-col gap-5 border-r border-white/5 bg-ink-900/80 p-4 backdrop-blur-xl">
      <div className="flex items-center justify-between">
        <Logo />
        <button className="lg:hidden" onClick={() => setMobile(false)} aria-label="Fermer le menu">
          <X className="h-5 w-5 text-slate-400" />
        </button>
      </div>
      <GuildSwitcher />
      <nav className="flex-1 space-y-1 overflow-y-auto">
        {NAV.map(({ to, label, icon: Icon }) => (
          <NavLink
            key={to}
            to={`/guild/${guildId}/${to}`}
            onClick={() => setMobile(false)}
            className={({ isActive }) =>
              cx(
                'group flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition-all duration-200',
                isActive ? 'bg-gradient-to-r from-violet-600/30 to-blue-600/10 text-white shadow-inner ring-1 ring-violet-500/30' : 'text-slate-400 hover:bg-white/5 hover:text-slate-100',
              )
            }
          >
            {({ isActive }) => (
              <>
                <Icon className={cx('h-4.5 w-4.5 transition-colors', isActive ? 'text-violet-300' : 'text-slate-500 group-hover:text-violet-300')} />
                {label}
              </>
            )}
          </NavLink>
        ))}
      </nav>
      <UserMenu me={me} />
    </aside>
  )
  return (
    <div className="flex h-full">
      <div className="hidden lg:block">{sidebar}</div>
      {mobile && (
        <div className="fixed inset-0 z-50 flex lg:hidden">
          <div className="animate-slide-up">{sidebar}</div>
          <div className="flex-1 bg-black/60" onClick={() => setMobile(false)} />
        </div>
      )}
      <main className="flex-1 overflow-y-auto">
        <div className="sticky top-0 z-30 flex items-center gap-3 border-b border-white/5 bg-ink-950/80 px-4 py-3 backdrop-blur lg:hidden">
          <button onClick={() => setMobile(true)} aria-label="Menu">
            <Menu className="h-5 w-5" />
          </button>
          <Logo />
        </div>
        <div className="mx-auto max-w-7xl p-4 pb-28 md:p-8 md:pb-28">
          {error ? <ErrorBox message={error} onRetry={reload} /> : !meta || !config ? <Spinner label="Chargement du serveur…" /> : children}
        </div>
      </main>
    </div>
  )
}
