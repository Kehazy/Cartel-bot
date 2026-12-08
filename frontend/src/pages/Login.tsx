import { Shield, Gift, Bot, Activity } from 'lucide-react'
import { useSearchParams } from 'react-router-dom'

export default function LoginPage() {
  const [params] = useSearchParams()
  const error = params.get('error')
  const features = [
    { icon: Shield, title: 'Sécurité avancée', text: 'Anti-raid, anti-nuke, honeypot, anti-phishing' },
    { icon: Gift, title: 'Giveaways vérifiables', text: 'Tirage équitable et auditable' },
    { icon: Bot, title: 'Automatisations', text: 'AutoMod, tickets, niveaux, messages programmés' },
    { icon: Activity, title: 'Temps réel', text: 'Journaux et statistiques en direct' },
  ]
  return (
    <div className="flex min-h-full items-center justify-center p-6">
      <div className="animate-slide-up w-full max-w-4xl">
        <div className="mb-10 text-center">
          <img src="/favicon.svg" alt="" className="animate-pulse-glow mx-auto mb-6 h-20 w-20 rounded-3xl" />
          <h1 className="text-5xl font-extrabold tracking-tight">
            <span className="text-white">LE</span> <span className="text-gradient">CARTEL</span>
          </h1>
          <p className="mt-3 text-lg text-slate-400">Le panneau de contrôle tout-en-un de votre serveur Discord.</p>
        </div>
        <div className="mb-10 grid gap-4 sm:grid-cols-2">
          {features.map(({ icon: Icon, title, text }) => (
            <div key={title} className="glass glow-border flex items-start gap-4 rounded-2xl p-5">
              <div className="rounded-xl bg-gradient-to-br from-violet-600/40 to-blue-600/20 p-2.5 text-violet-200">
                <Icon className="h-5 w-5" />
              </div>
              <div>
                <p className="font-semibold text-white">{title}</p>
                <p className="text-sm text-slate-400">{text}</p>
              </div>
            </div>
          ))}
        </div>
        <div className="text-center">
          {error && <p className="mb-4 rounded-xl border border-red-500/30 bg-red-500/10 p-3 text-sm text-red-200">{error}</p>}
          <a
            href="/api/auth/login"
            className="inline-flex items-center gap-3 rounded-2xl bg-[#5865F2] px-8 py-4 text-lg font-semibold text-white shadow-2xl shadow-indigo-900/50 transition hover:scale-[1.02] hover:bg-[#4752c4]"
          >
            <svg viewBox="0 0 24 24" className="h-6 w-6 fill-current" aria-hidden>
              <path d="M20.3 4.4A19.8 19.8 0 0 0 15.4 3l-.6 1.3a18.3 18.3 0 0 0-5.6 0L8.6 3a19.7 19.7 0 0 0-4.9 1.5C.6 9.1-.3 13.7.1 18.2a19.9 19.9 0 0 0 6 3l1.3-2.1c-.7-.3-1.4-.6-2-1l.5-.4a14.2 14.2 0 0 0 12.2 0l.5.4c-.6.4-1.3.7-2 1l1.3 2.1a19.8 19.8 0 0 0 6-3c.5-5.2-.8-9.8-3.6-13.8ZM8 15.5c-1.2 0-2.2-1.1-2.2-2.4S6.8 10.7 8 10.7s2.2 1.1 2.2 2.4-1 2.4-2.2 2.4Zm8 0c-1.2 0-2.2-1.1-2.2-2.4s1-2.4 2.2-2.4 2.2 1.1 2.2 2.4-1 2.4-2.2 2.4Z" />
            </svg>
            Se connecter avec Discord
          </a>
          <p className="mt-4 text-xs text-slate-500">Accès réservé au créateur du serveur et aux administrateurs.</p>
        </div>
      </div>
    </div>
  )
}
