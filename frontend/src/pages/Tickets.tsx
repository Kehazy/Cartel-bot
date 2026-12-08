import { Ticket as TicketIcon, Send, FileText, X, Settings2, Inbox } from 'lucide-react'
import { useState } from 'react'
import { useGuild, useSection } from '../context/GuildContext'
import { ChannelName, ChannelSelect, RoleMultiSelect, UserChip } from '../components/pickers'
import { Badge, Button, Card, Confirm, Empty, ErrorBox, Field, Grid, Input, Modal, NumberInput, PageHeader, SaveBar, Select, Spinner, Textarea, Toggle } from '../components/ui'
import { api, qs } from '../lib/api'
import { fmtDate, fmtRelative, useAction, useApi } from '../lib/hooks'
import type { Ticket } from '../lib/types'

function TranscriptModal({ id, onClose }: { id: number | null; onClose: () => void }) {
  const { guildId } = useGuild()
  const { data, error, loading } = useApi<Ticket>(id ? `/guilds/${guildId}/tickets/${id}` : null)
  return (
    <Modal open={id !== null} onClose={onClose} title={data ? `Ticket #${data.number}` : 'Ticket'} wide>
      {error ? (
        <ErrorBox message={error} />
      ) : loading || !data ? (
        <Spinner />
      ) : (
        <div className="space-y-3">
          <div className="flex flex-wrap gap-x-5 gap-y-1 text-sm text-slate-400">
            <span className="flex items-center gap-1">Auteur : <UserChip id={data.user_id} /></span>
            {data.claimed_by && <span className="flex items-center gap-1">Pris en charge : <UserChip id={data.claimed_by} /></span>}
            {data.closed_by && <span className="flex items-center gap-1">Fermé par : <UserChip id={data.closed_by} /></span>}
            <span>Ouvert le {fmtDate(data.created_at)}</span>
            {data.closed_at && <span>Fermé le {fmtDate(data.closed_at)}</span>}
          </div>
          {data.transcript ? (
            <pre className="max-h-[60vh] overflow-auto whitespace-pre-wrap rounded-xl bg-ink-900 p-4 font-mono text-xs text-slate-300">{data.transcript}</pre>
          ) : (
            <p className="rounded-xl bg-ink-800 p-4 text-sm text-slate-500">{data.status === 'open' ? 'La transcription sera enregistrée à la fermeture du ticket.' : 'Aucune transcription disponible.'}</p>
          )}
        </div>
      )}
    </Modal>
  )
}

function TicketList() {
  const { guildId } = useGuild()
  const [status, setStatus] = useState('open')
  const { data, error, loading, reload } = useApi<Ticket[]>(`/guilds/${guildId}/tickets${qs({ status: status || undefined })}`)
  const [view, setView] = useState<number | null>(null)
  const [closing, setClosing] = useState<Ticket | null>(null)
  const { busy, run } = useAction()
  return (
    <Card title="Tickets" icon={<Inbox className="h-4 w-4" />} actions={<div className="w-40"><Select value={status} onChange={setStatus} options={[{ value: 'open', label: 'Ouverts' }, { value: 'closed', label: 'Fermés' }, { value: '', label: 'Tous' }]} /></div>}>
      {error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : loading && !data ? (
        <Spinner />
      ) : !data?.length ? (
        <Empty icon={<TicketIcon className="h-6 w-6" />} title={status === 'open' ? 'Aucun ticket ouvert' : 'Aucun ticket'} />
      ) : (
        <div className="divide-y divide-white/5">
          {data.map((t) => (
            <div key={t.id} className="flex flex-wrap items-center gap-3 py-2.5">
              <span className="w-14 font-mono text-sm text-slate-400">#{t.number}</span>
              <Badge tone={t.status === 'open' ? 'green' : 'slate'}>{t.status === 'open' ? 'Ouvert' : 'Fermé'}</Badge>
              <UserChip id={t.user_id} />
              {t.status === 'open' && <span className="text-xs text-slate-500"><ChannelName id={t.channel_id} /></span>}
              {t.claimed_by && <span className="flex items-center gap-1 text-xs text-slate-500">pris par <UserChip id={t.claimed_by} /></span>}
              <span className="ml-auto text-xs text-slate-500" title={fmtDate(t.created_at)}>{fmtRelative(t.created_at)}</span>
              <Button variant="ghost" icon={<FileText className="h-4 w-4" />} onClick={() => setView(t.id)}>Détails</Button>
              {t.status === 'open' && <Button variant="ghost" icon={<X className="h-4 w-4" />} onClick={() => setClosing(t)}>Fermer</Button>}
            </div>
          ))}
        </div>
      )}
      <TranscriptModal id={view} onClose={() => setView(null)} />
      <Confirm
        open={!!closing}
        onClose={() => setClosing(null)}
        busy={busy}
        title={`Fermer le ticket #${closing?.number}`}
        message="La transcription sera enregistrée puis le salon supprimé."
        confirmLabel="Fermer le ticket"
        onConfirm={async () => {
          await run(() => api.post(`/guilds/${guildId}/tickets/${closing!.id}/close`), 'Ticket fermé')
          setClosing(null)
          reload()
        }}
      />
    </Card>
  )
}

export default function TicketsPage() {
  const { guildId } = useGuild()
  const { draft, update, dirty, saving, save, reset } = useSection('tickets')
  const [panelChannel, setPanelChannel] = useState<string | null>(null)
  const { busy, run } = useAction()
  if (!draft) return null
  const set = <K extends keyof typeof draft>(k: K, v: (typeof draft)[K]) => update((d) => ({ ...d, [k]: v }))
  return (
    <div className="space-y-6">
      <PageHeader title="Tickets" description="Support privé par salons dédiés, avec transcriptions" icon={<TicketIcon className="h-6 w-6" />} />
      <TicketList />
      <Grid>
        <Card title="Configuration" icon={<Settings2 className="h-4 w-4" />}>
          <div className="space-y-4">
            <Toggle checked={draft.enabled} onChange={(v) => set('enabled', v)} label="Activer les tickets" />
            <Field label="Catégorie des tickets"><ChannelSelect value={draft.category} kinds={['category']} onChange={(v) => set('category', v)} placeholder="Aucune (racine)" /></Field>
            <Field label="Rôles support" hint="Voient et gèrent tous les tickets"><RoleMultiSelect value={draft.support_roles} onChange={(v) => set('support_roles', v)} max={10} /></Field>
            <Field label="Salon des transcriptions"><ChannelSelect value={draft.log_channel} onChange={(v) => set('log_channel', v)} /></Field>
            <Field label="Tickets ouverts max par membre"><NumberInput value={draft.max_open_per_user} onChange={(v) => set('max_open_per_user', v)} min={1} max={10} /></Field>
            <Field label="Message d'accueil du ticket" hint="{user} = auteur du ticket"><Textarea value={draft.welcome_message} rows={3} maxLength={2000} onChange={(e) => set('welcome_message', e.target.value)} /></Field>
          </div>
        </Card>
        <Card title="Panneau d'ouverture" icon={<Send className="h-4 w-4" />} description="Message avec un bouton permettant aux membres d'ouvrir un ticket.">
          <div className="space-y-4">
            <Field label="Titre"><Input value={draft.panel_title} maxLength={256} onChange={(e) => set('panel_title', e.target.value)} /></Field>
            <Field label="Description"><Textarea value={draft.panel_description} rows={4} maxLength={4000} onChange={(e) => set('panel_description', e.target.value)} /></Field>
            <Field label="Texte du bouton"><Input value={draft.button_label} maxLength={80} onChange={(e) => set('button_label', e.target.value)} /></Field>
            <div className="rounded-xl border border-white/5 bg-ink-900/60 p-3">
              <Field label="Publier le panneau dans">
                <ChannelSelect value={panelChannel} onChange={setPanelChannel} placeholder="Choisir un salon" />
              </Field>
              <Button
                className="mt-3"
                busy={busy}
                disabled={!panelChannel || dirty || !draft.enabled}
                title={dirty ? 'Enregistrez avant de publier' : !draft.enabled ? 'Activez les tickets' : undefined}
                icon={<Send className="h-4 w-4" />}
                onClick={() => run(() => api.post(`/guilds/${guildId}/tickets/panel`, { channel_id: panelChannel }), 'Panneau publié')}
              >
                Publier
              </Button>
            </div>
          </div>
        </Card>
      </Grid>
      <SaveBar dirty={dirty} saving={saving} onSave={save} onReset={reset} />
    </div>
  )
}
