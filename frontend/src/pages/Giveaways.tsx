import { Gift, Plus, Trophy, RefreshCw, Square, Trash2, ShieldCheck, ShieldX, Users, Clock, Settings2, Eye } from 'lucide-react'
import { useState } from 'react'
import { useGuild, useSection } from '../context/GuildContext'
import { ChannelName, ChannelSelect, RoleName, RoleSelect, UserChip } from '../components/pickers'
import { Badge, Button, Card, ColorInput, Confirm, Empty, ErrorBox, Field, Grid, Input, Modal, NumberInput, PageHeader, SaveBar, Spinner, Textarea, Toggle } from '../components/ui'
import { api } from '../lib/api'
import { fmtDate, fmtRelative, useAction, useApi } from '../lib/hooks'
import type { Giveaway } from '../lib/types'

const DURATIONS = [
  { label: '10 min', minutes: 10 },
  { label: '1 h', minutes: 60 },
  { label: '1 jour', minutes: 1440 },
  { label: '3 jours', minutes: 4320 },
  { label: '1 semaine', minutes: 10080 },
]

function CreateModal({ open, onClose, onCreated }: { open: boolean; onClose: () => void; onCreated: () => void }) {
  const { guildId } = useGuild()
  const [channel, setChannel] = useState<string | null>(null)
  const [prize, setPrize] = useState('')
  const [description, setDescription] = useState('')
  const [winners, setWinners] = useState(1)
  const [duration, setDuration] = useState(1440)
  const [role, setRole] = useState<string | null>(null)
  const [age, setAge] = useState(0)
  const [level, setLevel] = useState(0)
  const { busy, run } = useAction()
  const submit = async () => {
    const r = await run(
      () =>
        api.post(`/guilds/${guildId}/giveaways`, {
          channel_id: channel,
          prize: prize.trim(),
          description: description.trim() || undefined,
          winners,
          duration_minutes: duration,
          required_role_id: role ?? undefined,
          min_account_age_days: age || undefined,
          min_level: level || undefined,
        }),
      'Giveaway lancé',
    )
    if (r) {
      setPrize('')
      setDescription('')
      onCreated()
      onClose()
    }
  }
  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Nouveau giveaway"
      wide
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>Annuler</Button>
          <Button busy={busy} disabled={!channel || !prize.trim()} onClick={submit} icon={<Gift className="h-4 w-4" />}>Lancer</Button>
        </>
      }
    >
      <div className="grid gap-4 md:grid-cols-2">
        <div className="space-y-4">
          <Field label="Salon"><ChannelSelect value={channel} onChange={setChannel} placeholder="Choisir un salon" /></Field>
          <Field label="Lot"><Input value={prize} onChange={(e) => setPrize(e.target.value)} maxLength={200} placeholder="Nitro 1 mois" /></Field>
          <Field label="Description" hint="Optionnelle"><Textarea value={description} onChange={(e) => setDescription(e.target.value)} maxLength={1000} rows={3} /></Field>
          <Field label="Gagnants"><NumberInput value={winners} onChange={setWinners} min={1} max={50} /></Field>
        </div>
        <div className="space-y-4">
          <Field label="Durée">
            <div className="mb-2 flex flex-wrap gap-1.5">
              {DURATIONS.map((d) => (
                <button key={d.minutes} type="button" onClick={() => setDuration(d.minutes)} className={`rounded-lg px-2.5 py-1 text-xs transition ${duration === d.minutes ? 'bg-violet-600 text-white' : 'bg-ink-800 text-slate-300 hover:bg-ink-700'}`}>
                  {d.label}
                </button>
              ))}
            </div>
            <NumberInput value={duration} onChange={setDuration} min={1} max={60 * 24 * 60} suffix="min" />
          </Field>
          <p className="text-xs font-medium uppercase tracking-wide text-slate-500">Conditions de participation</p>
          <Field label="Rôle requis"><RoleSelect value={role} onChange={setRole} placeholder="Aucun" /></Field>
          <Field label="Âge minimum du compte"><NumberInput value={age} onChange={setAge} min={0} max={3650} suffix="jours" /></Field>
          <Field label="Niveau minimum" hint="Nécessite le module Niveaux"><NumberInput value={level} onChange={setLevel} min={0} max={1000} /></Field>
        </div>
      </div>
    </Modal>
  )
}

function DetailModal({ id, onClose, onChanged }: { id: number | null; onClose: () => void; onChanged: () => void }) {
  const { guildId } = useGuild()
  const { data, error, loading, reload } = useApi<Giveaway>(id ? `/guilds/${guildId}/giveaways/${id}` : null)
  const { busy, run } = useAction()
  const [rerollCount, setRerollCount] = useState(1)
  const [confirm, setConfirm] = useState<'end' | 'delete' | null>(null)
  const act = async (fn: () => Promise<unknown>, msg: string) => {
    const r = await run(fn, msg)
    if (r !== undefined) {
      reload()
      onChanged()
    }
  }
  return (
    <Modal open={id !== null} onClose={onClose} title={data ? `🎉 ${data.prize}` : 'Giveaway'} wide>
      {error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : loading || !data ? (
        <Spinner />
      ) : (
        <div className="space-y-5">
          <div className="grid gap-3 text-sm sm:grid-cols-2">
            <p><span className="text-slate-500">Statut :</span> <Badge tone={data.status === 'running' ? 'green' : 'slate'}>{data.status === 'running' ? 'En cours' : 'Terminé'}</Badge></p>
            <p><span className="text-slate-500">Salon :</span> <ChannelName id={data.channel_id} /></p>
            <p><span className="text-slate-500">{data.status === 'running' ? 'Fin' : 'Terminé'} :</span> {fmtDate(data.ends_at)}</p>
            <p className="flex items-center gap-1"><span className="text-slate-500">Organisateur :</span> <UserChip id={data.host_id} /></p>
            <p><span className="text-slate-500">Gagnants :</span> {data.winners_count} · <span className="text-slate-500">Participants :</span> {data.entries}</p>
            <p><span className="text-slate-500">Relances :</span> {data.rerolls}</p>
            {(data.required_role_id || data.min_account_age_days > 0 || data.min_level > 0) && (
              <p className="sm:col-span-2">
                <span className="text-slate-500">Conditions :</span>{' '}
                {data.required_role_id && <>rôle <RoleName id={data.required_role_id} />{' '}</>}
                {data.min_account_age_days > 0 && <>· compte ≥ {data.min_account_age_days} j </>}
                {data.min_level > 0 && <>· niveau ≥ {data.min_level}</>}
              </p>
            )}
          </div>

          {data.winner_ids.length > 0 && (
            <div>
              <p className="mb-2 flex items-center gap-2 text-sm font-medium text-amber-200"><Trophy className="h-4 w-4" /> Gagnants</p>
              <div className="flex flex-wrap gap-2">{data.winner_ids.map((w) => <span key={w} className="rounded-xl bg-amber-500/10 px-2 py-1"><UserChip id={w} /></span>)}</div>
            </div>
          )}

          <div className="rounded-xl border border-white/5 bg-ink-900/60 p-4 text-xs">
            <p className="mb-2 flex items-center gap-2 text-sm font-medium text-slate-200"><ShieldCheck className="h-4 w-4 text-violet-300" /> Tirage vérifiable</p>
            <p className="break-all text-slate-400"><span className="text-slate-500">Engagement SHA-256 :</span> <code>{data.commitment}</code></p>
            {data.seed ? (
              <>
                <p className="mt-1 break-all text-slate-400"><span className="text-slate-500">Graine révélée :</span> <code>{data.seed}</code></p>
                {data.verification && (
                  <div className="mt-2 space-y-1">
                    <p className={data.verification.commitment_valid ? 'text-emerald-300' : 'text-red-300'}>
                      {data.verification.commitment_valid ? <ShieldCheck className="mr-1 inline h-3.5 w-3.5" /> : <ShieldX className="mr-1 inline h-3.5 w-3.5" />}
                      {data.verification.commitment_valid ? 'SHA256(graine) correspond à l’engagement publié au lancement.' : 'La graine ne correspond pas à l’engagement !'}
                    </p>
                    <p className="text-slate-400">{data.verification.algorithm}</p>
                    <p className="text-slate-400">Tirage initial recalculé : {data.verification.recomputed_winners.length ? data.verification.recomputed_winners.join(', ') : 'aucun participant'}</p>
                  </div>
                )}
              </>
            ) : (
              <p className="mt-1 text-slate-500">La graine sera révélée à la fin du giveaway pour permettre à chacun de vérifier le tirage.</p>
            )}
          </div>

          {data.participants && data.participants.length > 0 && (
            <details className="rounded-xl bg-ink-800/50 p-3">
              <summary className="cursor-pointer text-sm text-slate-300"><Users className="mr-1 inline h-4 w-4" /> Participants ({data.participants.length})</summary>
              <div className="mt-2 flex max-h-48 flex-wrap gap-2 overflow-y-auto">{data.participants.slice(0, 200).map((p) => <UserChip key={p} id={p} />)}</div>
              {data.participants.length > 200 && <p className="mt-2 text-xs text-slate-500">… et {data.participants.length - 200} autres</p>}
            </details>
          )}

          <div className="flex flex-wrap items-end gap-2 border-t border-white/5 pt-4">
            {data.status === 'running' ? (
              <Button variant="secondary" icon={<Square className="h-4 w-4" />} onClick={() => setConfirm('end')}>Terminer maintenant</Button>
            ) : (
              <>
                <div className="w-32"><Field label="Gagnants à relancer"><NumberInput value={rerollCount} onChange={setRerollCount} min={1} max={data.winners_count} /></Field></div>
                <Button variant="secondary" busy={busy} icon={<RefreshCw className="h-4 w-4" />} onClick={() => act(() => api.post(`/guilds/${guildId}/giveaways/${data.id}/reroll`, { count: rerollCount }), 'Nouveau tirage effectué')}>Relancer</Button>
              </>
            )}
            <Button variant="danger" className="ml-auto" icon={<Trash2 className="h-4 w-4" />} onClick={() => setConfirm('delete')}>Supprimer</Button>
          </div>
        </div>
      )}
      <Confirm
        open={confirm !== null}
        onClose={() => setConfirm(null)}
        busy={busy}
        title={confirm === 'end' ? 'Terminer le giveaway ?' : 'Supprimer le giveaway ?'}
        message={confirm === 'end' ? 'Le tirage sera effectué immédiatement.' : 'Le message Discord et l’historique du giveaway seront supprimés.'}
        confirmLabel={confirm === 'end' ? 'Terminer' : 'Supprimer'}
        onConfirm={async () => {
          if (confirm === 'end') await act(() => api.post(`/guilds/${guildId}/giveaways/${id}/end`), 'Giveaway terminé')
          else {
            const r = await run(() => api.del(`/guilds/${guildId}/giveaways/${id}`), 'Giveaway supprimé')
            if (r !== undefined) {
              onChanged()
              onClose()
            }
          }
          setConfirm(null)
        }}
      />
    </Modal>
  )
}

function GiveawaySettings() {
  const { draft, update, dirty, saving, save, reset } = useSection('giveaways')
  if (!draft) return null
  return (
    <>
      <Card title="Paramètres" icon={<Settings2 className="h-4 w-4" />}>
        <Grid>
          <Field label="Couleur des embeds"><ColorInput value={draft.color} onChange={(v) => update((d) => ({ ...d, color: v }))} /></Field>
          <div className="pt-6"><Toggle checked={draft.dm_winners} onChange={(v) => update((d) => ({ ...d, dm_winners: v }))} label="Prévenir les gagnants en MP" /></div>
        </Grid>
      </Card>
      <SaveBar dirty={dirty} saving={saving} onSave={save} onReset={reset} />
    </>
  )
}

export default function GiveawaysPage() {
  const { guildId } = useGuild()
  const { data, error, loading, reload } = useApi<Giveaway[]>(`/guilds/${guildId}/giveaways`)
  const [creating, setCreating] = useState(false)
  const [selected, setSelected] = useState<number | null>(null)
  const running = data?.filter((g) => g.status === 'running') ?? []
  const ended = data?.filter((g) => g.status === 'ended') ?? []

  const row = (g: Giveaway) => (
    <button key={g.id} onClick={() => setSelected(g.id)} className="flex w-full items-center gap-4 rounded-xl p-3 text-left transition hover:bg-white/[0.03]">
      <div className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-xl ${g.status === 'running' ? 'bg-violet-500/15 text-violet-300' : 'bg-ink-700 text-slate-400'}`}><Gift className="h-5 w-5" /></div>
      <div className="min-w-0 flex-1">
        <p className="truncate font-medium text-slate-100">{g.prize}</p>
        <p className="text-xs text-slate-500"><ChannelName id={g.channel_id} /> · {g.winners_count} gagnant(s) · {g.entries} participant(s)</p>
      </div>
      <div className="text-right text-xs text-slate-400">
        <p className="flex items-center justify-end gap-1"><Clock className="h-3.5 w-3.5" />{g.status === 'running' ? `fin ${fmtRelative(g.ends_at)}` : `terminé ${fmtRelative(g.ends_at)}`}</p>
        {g.status === 'ended' && <p className="text-amber-300/80">{g.winner_ids.length} gagnant(s)</p>}
      </div>
      <Eye className="h-4 w-4 text-slate-500" />
    </button>
  )

  return (
    <div className="space-y-6">
      <PageHeader title="Giveaways" description="Tirages au sort vérifiables avec participation par bouton" icon={<Gift className="h-6 w-6" />} actions={<Button icon={<Plus className="h-4 w-4" />} onClick={() => setCreating(true)}>Nouveau giveaway</Button>} />
      {error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : loading && !data ? (
        <Spinner />
      ) : (
        <div className="grid gap-4 xl:grid-cols-2">
          <Card title={`En cours (${running.length})`} icon={<Clock className="h-4 w-4" />}>
            {running.length ? <div className="space-y-1">{running.map(row)}</div> : <Empty icon={<Gift className="h-6 w-6" />} title="Aucun giveaway en cours"><Button className="mt-3" variant="secondary" onClick={() => setCreating(true)}>Créer un giveaway</Button></Empty>}
          </Card>
          <Card title={`Historique (${ended.length})`} icon={<Trophy className="h-4 w-4" />}>
            {ended.length ? <div className="max-h-[32rem] space-y-1 overflow-y-auto">{ended.map(row)}</div> : <Empty icon={<Trophy className="h-6 w-6" />} title="Aucun giveaway terminé" />}
          </Card>
        </div>
      )}
      <GiveawaySettings />
      <CreateModal open={creating} onClose={() => setCreating(false)} onCreated={reload} />
      <DetailModal id={selected} onClose={() => setSelected(null)} onChanged={reload} />
    </div>
  )
}
