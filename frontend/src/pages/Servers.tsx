import { Plus, ArrowRight, Server } from 'lucide-react'
import { Link } from 'react-router-dom'
import { GuildIcon, Logo, UserMenu } from '../components/Layout'
import { Empty, ErrorBox, Spinner } from '../components/ui'
import { useApi } from '../lib/hooks'
import type { GuildSummary, Me } from '../lib/types'

export default function ServersPage({ me }: { me: Me }) {
  const { data, error, loading, reload } = useApi<GuildSummary[]>('/guilds')
  const sorted = [...(data ?? [])].sort((a, b) => Number(b.bot_present) - Number(a.bot_present) || a.name.localeCompare(b.name))
  return (
    <div className="mx-auto max-w-6xl p-6">
      <header className="mb-10 flex items-center justify-between">
        <Logo />
        <div className="w-64">
          <UserMenu me={me} />
        </div>
      </header>
      <h1 className="animate-fade-in text-3xl font-bold text-white">Vos serveurs</h1>
      <p className="mb-8 text-slate-400">Choisissez un serveur à gérer ou ajoutez Le Cartel à un nouveau serveur.</p>
      {loading && !data ? (
        <Spinner />
      ) : error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : sorted.length === 0 ? (
        <Empty icon={<Server className="h-6 w-6" />} title="Aucun serveur gérable">
          Le panel est réservé au créateur du serveur et aux administrateurs.
        </Empty>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {sorted.map((g, i) => (
            <div key={g.id} className="glass glow-border animate-slide-up flex flex-col items-center gap-3 rounded-2xl p-6 text-center transition hover:-translate-y-1" style={{ animationDelay: `${i * 30}ms` }}>
              <GuildIcon guild={g} size="lg" />
              <p className="w-full truncate font-semibold text-white">{g.name}</p>
              {g.bot_present ? (
                <Link to={`/guild/${g.id}/overview`} className="inline-flex items-center gap-2 rounded-xl bg-gradient-to-r from-violet-600 to-blue-600 px-4 py-2 text-sm font-medium text-white">
                  Gérer <ArrowRight className="h-4 w-4" />
                </Link>
              ) : (
                <a href={g.invite_url} target="_blank" rel="noreferrer" onClick={() => setTimeout(reload, 8000)} className="inline-flex items-center gap-2 rounded-xl bg-ink-700 px-4 py-2 text-sm font-medium text-slate-200 hover:bg-ink-600">
                  <Plus className="h-4 w-4" /> Inviter Le Cartel
                </a>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  )
}
