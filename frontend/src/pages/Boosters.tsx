import { Rocket, Send, Sparkles, Users } from 'lucide-react'
import { useGuild, useSection } from '../context/GuildContext'
import { EmbedEditor, Variables } from '../components/EmbedEditor'
import { ChannelSelect, RoleSelect } from '../components/pickers'
import { Button, Card, Empty, ErrorBox, Field, PageHeader, SaveBar, Spinner, Stat, Textarea, Toggle } from '../components/ui'
import { api } from '../lib/api'
import { fmtDate, fmtRelative, useAction, useApi } from '../lib/hooks'

interface Booster {
  id: string
  username: string
  display_name: string
  avatar: string
  since: number
}

function BoostersList() {
  const { guildId } = useGuild()
  const { data, error, loading, reload } = useApi<{ boosters: Booster[]; boost_count: number; tier: number }>(`/guilds/${guildId}/boosters`)
  if (error) return <ErrorBox message={error} onRetry={reload} />
  if (loading && !data) return <Spinner />
  if (!data) return null
  return (
    <>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <Stat label="Boosts" value={data.boost_count} icon={<Rocket className="h-4 w-4" />} tone="pink" />
        <Stat label="Niveau" value={data.tier} icon={<Sparkles className="h-4 w-4" />} tone="violet" sub={data.tier < 3 ? `${[2, 7, 14][data.tier] - data.boost_count > 0 ? [2, 7, 14][data.tier] - data.boost_count : 0} boost(s) avant le niveau ${data.tier + 1}` : 'Niveau maximal'} />
        <Stat label="Boosters" value={data.boosters.length} icon={<Users className="h-4 w-4" />} tone="blue" />
      </div>
      <Card title="Membres qui boostent" icon={<Rocket className="h-4 w-4" />}>
        {data.boosters.length === 0 ? (
          <Empty icon={<Rocket className="h-6 w-6" />} title="Aucun booster pour le moment" />
        ) : (
          <div className="grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
            {data.boosters.map((b) => (
              <div key={b.id} className="flex items-center gap-3 rounded-xl bg-ink-800/60 p-3">
                <img src={b.avatar} alt="" className="h-10 w-10 rounded-full ring-2 ring-pink-500/40" />
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium text-slate-100">{b.display_name}</p>
                  <p className="text-xs text-slate-500" title={fmtDate(b.since)}>Booste depuis {fmtRelative(b.since).replace(/^il y a /, '')}</p>
                </div>
              </div>
            ))}
          </div>
        )}
      </Card>
    </>
  )
}

export default function BoostersPage() {
  const { guildId } = useGuild()
  const { draft, update, dirty, saving, save, reset } = useSection('boost')
  const { busy, run } = useAction()
  return (
    <div className="space-y-6">
      <PageHeader
        title="Boosters"
        description="Remerciements automatiques et suivi des boosts"
        icon={<Rocket className="h-6 w-6" />}
        actions={
          <Button variant="secondary" busy={busy} disabled={dirty || !draft?.channel} title={dirty ? 'Enregistrez avant de tester' : undefined} icon={<Send className="h-4 w-4" />} onClick={() => run(() => api.post(`/guilds/${guildId}/boost/test`), 'Message de test envoyé')}>
            Envoyer un test
          </Button>
        }
      />
      <BoostersList />
      {draft && (
        <>
          <Card title="Notification de boost" description="Envoyée à chaque nouveau boost (une seule fois par membre et par période de boost).">
            <div className="space-y-4">
              <Toggle checked={draft.enabled} onChange={(v) => update((d) => ({ ...d, enabled: v }))} label="Activer les notifications de boost" />
              <div className="grid gap-4 md:grid-cols-2">
                <Field label="Salon"><ChannelSelect value={draft.channel} onChange={(v) => update((d) => ({ ...d, channel: v }))} /></Field>
                <Field label="Rôle de remerciement" hint="Ajouté au membre lors du boost"><RoleSelect value={draft.reward_role} onChange={(v) => update((d) => ({ ...d, reward_role: v }))} /></Field>
              </div>
              <Field label="Message (hors embed)" hint="Le membre n’est mentionné que s’il apparaît dans ce message">
                <Textarea value={draft.message} rows={2} maxLength={2000} onChange={(e) => update((d) => ({ ...d, message: e.target.value }))} />
              </Field>
              <Variables />
            </div>
          </Card>
          <Card title="Embed">
            <EmbedEditor value={draft.embed} onChange={(v) => update((d) => ({ ...d, embed: v }))} />
          </Card>
          <SaveBar dirty={dirty} saving={saving} onSave={save} onReset={reset} />
        </>
      )}
    </div>
  )
}
