import { lazy, Suspense, useEffect, useState } from 'react'
import { Navigate, Route, Routes, useParams } from 'react-router-dom'
import { GuildLayout } from './components/Layout'
import { Spinner, Toaster } from './components/ui'
import { GuildProvider } from './context/GuildContext'
import { api } from './lib/api'
import type { Me } from './lib/types'
const AutoModPage = lazy(() => import('./pages/AutoMod'))
const AdvicePage = lazy(() => import('./pages/Advice'))
const ChannelsPage = lazy(() => import('./pages/Channels'))
const AutomationsPage = lazy(() => import('./pages/Automations'))
const BoostersPage = lazy(() => import('./pages/Boosters'))
const GiveawaysPage = lazy(() => import('./pages/Giveaways'))
import LoginPage from './pages/Login'
const LogsPage = lazy(() => import('./pages/Logs'))
const ModerationPage = lazy(() => import('./pages/Moderation'))
const OverviewPage = lazy(() => import('./pages/Overview'))
const SecurityPage = lazy(() => import('./pages/Security'))
import ServersPage from './pages/Servers'
const SettingsPage = lazy(() => import('./pages/Settings'))
const TicketsPage = lazy(() => import('./pages/Tickets'))
const WelcomePage = lazy(() => import('./pages/Welcome'))

function GuildRoutes({ me }: { me: Me }) {
  const { guildId } = useParams()
  if (!guildId || !/^\d{15,20}$/.test(guildId)) return <Navigate to="/" replace />
  return (
    <GuildProvider guildId={guildId}>
      <GuildLayout me={me}>
        <Suspense fallback={<Spinner />}>
        <Routes>
          <Route path="overview" element={<OverviewPage />} />
          <Route path="security" element={<SecurityPage />} />
          <Route path="advice" element={<AdvicePage />} />
          <Route path="moderation" element={<ModerationPage />} />
          <Route path="channels" element={<ChannelsPage />} />
          <Route path="giveaways" element={<GiveawaysPage />} />
          <Route path="boosters" element={<BoostersPage />} />
          <Route path="welcome" element={<WelcomePage />} />
          <Route path="automod" element={<AutoModPage />} />
          <Route path="tickets" element={<TicketsPage />} />
          <Route path="logs" element={<LogsPage />} />
          <Route path="automations" element={<AutomationsPage />} />
          <Route path="settings" element={<SettingsPage />} />
          <Route path="*" element={<Navigate to="overview" replace />} />
        </Routes>
        </Suspense>
      </GuildLayout>
    </GuildProvider>
  )
}

export default function App() {
  const [me, setMe] = useState<Me | null | undefined>(undefined)

  useEffect(() => {
    api.get<Me>('/auth/me').then(setMe).catch(() => setMe(null))
    const onUnauthorized = () => setMe(null)
    window.addEventListener('nexus:unauthorized', onUnauthorized)
    return () => window.removeEventListener('nexus:unauthorized', onUnauthorized)
  }, [])

  if (me === undefined) return <Spinner label="Connexion…" />

  return (
    <>
      <Toaster />
      <Routes>
        <Route path="/login" element={me ? <Navigate to="/" replace /> : <LoginPage />} />
        {me ? (
          <>
            <Route path="/" element={<ServersPage me={me} />} />
            <Route path="/guild/:guildId/*" element={<GuildRoutes me={me} />} />
          </>
        ) : (
          <Route path="*" element={<Navigate to="/login" replace />} />
        )}
      </Routes>
    </>
  )
}
