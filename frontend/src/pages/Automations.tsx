import { Workflow, MessageSquareReply, CalendarClock, SmilePlus, Lightbulb, TrendingUp, Plus, Pencil, Trash2, ThumbsUp, ThumbsDown, RotateCcw, Award } from 'lucide-react'
import { useState } from 'react'
import { useGuild, useSection } from '../context/GuildContext'
import { Variables } from '../components/EmbedEditor'
import { ChannelMultiSelect, ChannelName, ChannelSelect, RoleName, RoleSelect, UserChip } from '../components/pickers'
import { Badge, Button, Card, ColorInput, Confirm, Empty, ErrorBox, Field, Grid, Input, Modal, NumberInput, PageHeader, SaveBar, Select, Spinner, Tabs, TagInput, Textarea, Toggle } from '../components/ui'
import { api } from '../lib/api'
import { fmtDate, fmtRelative, toast, useAction, useApi } from '../lib/hooks'
import type { Autoresponder, LevelEntry, Scheduled, Suggestion } from '../lib/types'

type Tab = 'responders' | 'scheduled' | 'reactions' | 'suggestions' | 'levels'

// ------------------------------------------------------------------ réponses automatiques

const MATCH_LABELS: Record<Autoresponder['match_type'], string> = { exact: 'Message exact', contains: 'Contient', starts_with: 'Commence par', regex: 'Expression régulière' }
const EMPTY_RESPONDER: Omit<Autoresponder, 'id'> = { trigger: '', match_type: 'contains', response: '', reply: true, enabled: true }

function Responders() {
  const { guildId } = useGuild()
  const { data, error, loading, reload } = useApi<Autoresponder[]>(`/guilds/${guildId}/autoresponders`)
  const [edit, setEdit] = useState<(Omit<Autoresponder, 'id'> & { id?: number }) | null>(null)
  const [del, setDel] = useState<Autoresponder | null>(null)
  const { busy, run } = useAction()
  const submit = async () => {
    if (!edit) return
    const { id, ...body } = edit
    const r = await run(() => (id ? api.put(`/guilds/${guildId}/autoresponders/${id}`, body) : api.post(`/guilds/${guildId}/autoresponders`, body)), 'Réponse automatique enregistrée')
    if (r) {
      setEdit(null)
      reload()
    }
  }
  return (
    <Card title="Réponses automatiques" icon={<MessageSquareReply className="h-4 w-4" />} description="Le bot répond quand un message correspond au déclencheur (ignorées pour les bots)." actions={<Button icon={<Plus className="h-4 w-4" />} onClick={() => setEdit({ ...EMPTY_RESPONDER })}>Ajouter</Button>}>
      {error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : loading && !data ? (
        <Spinner />
      ) : !data?.length ? (
        <Empty icon={<MessageSquareReply className="h-6 w-6" />} title="Aucune réponse automatique" />
      ) : (
        <div className="divide-y divide-white/5">
          {data.map((a) => (
            <div key={a.id} className={`flex items-center gap-3 py-2.5 ${a.enabled ? '' : 'opacity-50'}`}>
              <Badge tone="blue">{MATCH_LABELS[a.match_type]}</Badge>
              <code className="max-w-[30%] truncate text-sm text-violet-200">{a.trigger}</code>
              <span className="text-slate-600">→</span>
              <span className="min-w-0 flex-1 truncate text-sm text-slate-300">{a.response}</span>
              <Toggle checked={a.enabled} onChange={async (v) => { await run(() => api.put(`/guilds/${guildId}/autoresponders/${a.id}`, { ...a, enabled: v })); reload() }} />
              <Button variant="ghost" onClick={() => setEdit({ ...a })} aria-label="Modifier"><Pencil className="h-4 w-4" /></Button>
              <Button variant="ghost" onClick={() => setDel(a)} aria-label="Supprimer"><Trash2 className="h-4 w-4" /></Button>
            </div>
          ))}
        </div>
      )}
      <Modal
        open={!!edit}
        onClose={() => setEdit(null)}
        title={edit?.id ? 'Modifier la réponse' : 'Nouvelle réponse automatique'}
        footer={<><Button variant="ghost" onClick={() => setEdit(null)}>Annuler</Button><Button busy={busy} disabled={!edit?.trigger.trim() || !edit?.response.trim()} onClick={submit}>Enregistrer</Button></>}
      >
        {edit && (
          <div className="space-y-4">
            <div className="grid grid-cols-[1fr_1.5fr] gap-3">
              <Field label="Type"><Select value={edit.match_type} onChange={(v) => setEdit({ ...edit, match_type: v as Autoresponder['match_type'] })} options={Object.entries(MATCH_LABELS).map(([value, label]) => ({ value, label }))} /></Field>
              <Field label="Déclencheur" hint={edit.match_type === 'regex' ? 'Syntaxe Rust regex, insensible à la casse' : 'Insensible à la casse'}><Input value={edit.trigger} maxLength={200} onChange={(e) => setEdit({ ...edit, trigger: e.target.value })} /></Field>
            </div>
            <Field label="Réponse"><Textarea value={edit.response} rows={4} maxLength={2000} onChange={(e) => setEdit({ ...edit, response: e.target.value })} /></Field>
            <Variables />
            <Toggle checked={edit.reply} onChange={(v) => setEdit({ ...edit, reply: v })} label="Répondre au message (citation)" />
            <Toggle checked={edit.enabled} onChange={(v) => setEdit({ ...edit, enabled: v })} label="Activée" />
          </div>
        )}
      </Modal>
      <Confirm open={!!del} onClose={() => setDel(null)} busy={busy} title="Supprimer cette réponse ?" message={`Déclencheur : ${del?.trigger ?? ''}`} confirmLabel="Supprimer" onConfirm={async () => { await run(() => api.del(`/guilds/${guildId}/autoresponders/${del!.id}`), 'Supprimée'); setDel(null); reload() }} />
    </Card>
  )
}

// ------------------------------------------------------------------ messages programmés

type ScheduledDraft = { id?: number; channel_id: string | null; content: string; embed_title: string; embed_description: string; embed_color: string; next_run: number; interval_minutes: number; enabled: boolean }

function toLocalInput(ts: number) {
  const d = new Date(ts * 1000)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`
}

const INTERVALS = [
  { value: '0', label: 'Une seule fois' },
  { value: '60', label: 'Toutes les heures' },
  { value: '360', label: 'Toutes les 6 heures' },
  { value: '1440', label: 'Tous les jours' },
  { value: '10080', label: 'Toutes les semaines' },
  { value: 'custom', label: 'Personnalisé…' },
]

function ScheduledMessages() {
  const { guildId } = useGuild()
  const { data, error, loading, reload } = useApi<Scheduled[]>(`/guilds/${guildId}/scheduled`)
  const [edit, setEdit] = useState<ScheduledDraft | null>(null)
  const [custom, setCustom] = useState(false)
  const [del, setDel] = useState<Scheduled | null>(null)
  const { busy, run } = useAction()
  const open = (s?: Scheduled) => {
    const d: ScheduledDraft = s
      ? { ...s }
      : { channel_id: null, content: '', embed_title: '', embed_description: '', embed_color: '#8b5cf6', next_run: Math.ceil(Date.now() / 1000 / 300) * 300 + 300, interval_minutes: 0, enabled: true }
    setCustom(!INTERVALS.some((i) => i.value === String(d.interval_minutes)))
    setEdit(d)
  }
  const submit = async () => {
    if (!edit) return
    const { id, ...body } = edit
    const r = await run(() => (id ? api.put(`/guilds/${guildId}/scheduled/${id}`, body) : api.post(`/guilds/${guildId}/scheduled`, body)), 'Message programmé enregistré')
    if (r) {
      setEdit(null)
      reload()
    }
  }
  const empty = edit && !edit.content.trim() && !edit.embed_title.trim() && !edit.embed_description.trim()
  return (
    <Card title="Messages programmés" icon={<CalendarClock className="h-4 w-4" />} description="Envoi ponctuel ou récurrent (vérifié toutes les 5 secondes)." actions={<Button icon={<Plus className="h-4 w-4" />} onClick={() => open()}>Programmer</Button>}>
      {error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : loading && !data ? (
        <Spinner />
      ) : !data?.length ? (
        <Empty icon={<CalendarClock className="h-6 w-6" />} title="Aucun message programmé" />
      ) : (
        <div className="divide-y divide-white/5">
          {data.map((s) => (
            <div key={s.id} className={`flex flex-wrap items-center gap-3 py-2.5 ${s.enabled ? '' : 'opacity-50'}`}>
              <span className="text-sm text-slate-300"><ChannelName id={s.channel_id} /></span>
              <span className="min-w-0 flex-1 truncate text-sm text-slate-400">{s.embed_title || s.content || s.embed_description}</span>
              <Badge tone={s.interval_minutes ? 'violet' : 'slate'}>{s.interval_minutes ? `toutes les ${s.interval_minutes >= 1440 && s.interval_minutes % 1440 === 0 ? `${s.interval_minutes / 1440} j` : s.interval_minutes >= 60 && s.interval_minutes % 60 === 0 ? `${s.interval_minutes / 60} h` : `${s.interval_minutes} min`}` : 'unique'}</Badge>
              <span className="text-xs text-slate-500" title={fmtDate(s.next_run)}>{s.enabled ? `prochain : ${fmtRelative(s.next_run)}` : s.last_run ? `envoyé ${fmtRelative(s.last_run)}` : 'désactivé'}</span>
              <Button variant="ghost" onClick={() => open(s)} aria-label="Modifier"><Pencil className="h-4 w-4" /></Button>
              <Button variant="ghost" onClick={() => setDel(s)} aria-label="Supprimer"><Trash2 className="h-4 w-4" /></Button>
            </div>
          ))}
        </div>
      )}
      <Modal
        open={!!edit}
        onClose={() => setEdit(null)}
        wide
        title={edit?.id ? 'Modifier le message programmé' : 'Nouveau message programmé'}
        footer={<><Button variant="ghost" onClick={() => setEdit(null)}>Annuler</Button><Button busy={busy} disabled={!edit?.channel_id || !!empty} onClick={submit}>Enregistrer</Button></>}
      >
        {edit && (
          <div className="grid gap-4 md:grid-cols-2">
            <div className="space-y-4">
              <Field label="Salon"><ChannelSelect value={edit.channel_id} onChange={(v) => setEdit({ ...edit, channel_id: v })} placeholder="Choisir un salon" /></Field>
              <Field label="Premier envoi"><Input type="datetime-local" value={toLocalInput(edit.next_run)} onChange={(e) => e.target.value && setEdit({ ...edit, next_run: Math.floor(new Date(e.target.value).getTime() / 1000) })} /></Field>
              <Field label="Répétition">
                <Select value={custom ? 'custom' : String(edit.interval_minutes)} onChange={(v) => { if (v === 'custom') { setCustom(true); setEdit({ ...edit, interval_minutes: Math.max(edit.interval_minutes, 30) }) } else { setCustom(false); setEdit({ ...edit, interval_minutes: Number(v) }) } }} options={INTERVALS} />
              </Field>
              {custom && <Field label="Intervalle"><NumberInput value={edit.interval_minutes} onChange={(v) => setEdit({ ...edit, interval_minutes: v })} min={5} max={525600} suffix="min" /></Field>}
              <Toggle checked={edit.enabled} onChange={(v) => setEdit({ ...edit, enabled: v })} label="Activé" />
            </div>
            <div className="space-y-4">
              <Field label="Message"><Textarea value={edit.content} rows={3} maxLength={2000} onChange={(e) => setEdit({ ...edit, content: e.target.value })} /></Field>
              <Field label="Titre de l'embed"><Input value={edit.embed_title} maxLength={256} onChange={(e) => setEdit({ ...edit, embed_title: e.target.value })} /></Field>
              <Field label="Description de l'embed"><Textarea value={edit.embed_description} rows={3} maxLength={4000} onChange={(e) => setEdit({ ...edit, embed_description: e.target.value })} /></Field>
              <Field label="Couleur"><ColorInput value={edit.embed_color} onChange={(v) => setEdit({ ...edit, embed_color: v })} /></Field>
            </div>
          </div>
        )}
      </Modal>
      <Confirm open={!!del} onClose={() => setDel(null)} busy={busy} title="Supprimer ce message programmé ?" message="Il ne sera plus envoyé." confirmLabel="Supprimer" onConfirm={async () => { await run(() => api.del(`/guilds/${guildId}/scheduled/${del!.id}`), 'Supprimé'); setDel(null); reload() }} />
    </Card>
  )
}

// ------------------------------------------------------------------ réactions automatiques

function AutoReactions() {
  const { draft, update, dirty, saving, save, reset } = useSection('auto_reactions')
  if (!draft) return null
  const set = (i: number, patch: Partial<(typeof draft)[number]>) => update((d) => d.map((r, j) => (j === i ? { ...r, ...patch } : r)))
  return (
    <>
      <Card
        title="Réactions automatiques"
        icon={<SmilePlus className="h-4 w-4" />}
        description="Ajoute des réactions aux messages d'un salon et/ou contenant un mot-clé. Emojis Unicode (👍) ou personnalisés (<:nom:id>)."
        actions={<Button icon={<Plus className="h-4 w-4" />} disabled={draft.length >= 50} onClick={() => update((d) => [...d, { channel: null, trigger: '', emojis: ['👍'] }])}>Règle</Button>}
      >
        {draft.length === 0 ? (
          <Empty icon={<SmilePlus className="h-6 w-6" />} title="Aucune règle" />
        ) : (
          <div className="space-y-2">
            {draft.map((r, i) => (
              <div key={i} className="grid items-end gap-3 rounded-xl bg-ink-800/60 p-3 md:grid-cols-[1fr_1fr_1.5fr_auto]">
                <Field label="Salon"><ChannelSelect value={r.channel} onChange={(v) => set(i, { channel: v })} placeholder="Tous les salons" /></Field>
                <Field label="Mot-clé"><Input value={r.trigger} maxLength={100} placeholder="optionnel" onChange={(e) => set(i, { trigger: e.target.value })} /></Field>
                <Field label="Emojis (1 à 10)"><TagInput value={r.emojis} onChange={(v) => set(i, { emojis: v })} max={10} placeholder="Emoji puis Entrée" /></Field>
                <Button variant="ghost" onClick={() => update((d) => d.filter((_, j) => j !== i))} aria-label="Supprimer"><Trash2 className="h-4 w-4" /></Button>
              </div>
            ))}
          </div>
        )}
      </Card>
      <SaveBar dirty={dirty} saving={saving} onSave={save} onReset={reset} />
    </>
  )
}

// ------------------------------------------------------------------ suggestions

const SUGG_STATUS: Record<Suggestion['status'], { label: string; tone: 'slate' | 'amber' | 'green' | 'red' }> = {
  pending: { label: 'En attente', tone: 'slate' },
  considered: { label: "À l'étude", tone: 'amber' },
  accepted: { label: 'Acceptée', tone: 'green' },
  rejected: { label: 'Refusée', tone: 'red' },
}

function Suggestions() {
  const { guildId } = useGuild()
  const cfg = useSection('suggestions')
  const { data, error, loading, reload } = useApi<Suggestion[]>(`/guilds/${guildId}/suggestions`)
  const [review, setReview] = useState<{ s: Suggestion; status: Suggestion['status']; note: string } | null>(null)
  const { busy, run } = useAction()
  if (!cfg.draft) return null
  return (
    <>
      <Card title="Configuration" icon={<Lightbulb className="h-4 w-4" />} description="Les membres proposent avec /suggest ; votes par boutons 👍 / 👎.">
        <div className="grid items-end gap-4 md:grid-cols-2">
          <Toggle checked={cfg.draft.enabled} onChange={(v) => cfg.update((d) => ({ ...d, enabled: v }))} label="Activer les suggestions" />
          <Field label="Salon des suggestions"><ChannelSelect value={cfg.draft.channel} onChange={(v) => cfg.update((d) => ({ ...d, channel: v }))} /></Field>
        </div>
      </Card>
      <Card title="Suggestions récentes">
        {error ? (
          <ErrorBox message={error} onRetry={reload} />
        ) : loading && !data ? (
          <Spinner />
        ) : !data?.length ? (
          <Empty icon={<Lightbulb className="h-6 w-6" />} title="Aucune suggestion" />
        ) : (
          <div className="divide-y divide-white/5">
            {data.map((s) => (
              <div key={s.id} className="flex flex-wrap items-start gap-3 py-3">
                <div className="min-w-0 flex-1">
                  <div className="mb-1 flex flex-wrap items-center gap-2 text-xs text-slate-500">
                    <span>#{s.id}</span>
                    <Badge tone={SUGG_STATUS[s.status].tone}>{SUGG_STATUS[s.status].label}</Badge>
                    <UserChip id={s.user_id} />
                    <span>{fmtRelative(s.created_at)}</span>
                  </div>
                  <p className="whitespace-pre-wrap text-sm text-slate-200">{s.content}</p>
                  {s.review_note && <p className="mt-1 text-xs italic text-slate-400">Note : {s.review_note}</p>}
                </div>
                <div className="flex items-center gap-3 text-sm">
                  <span className="flex items-center gap-1 text-emerald-300"><ThumbsUp className="h-4 w-4" />{s.upvotes}</span>
                  <span className="flex items-center gap-1 text-red-300"><ThumbsDown className="h-4 w-4" />{s.downvotes}</span>
                  <Button variant="secondary" onClick={() => setReview({ s, status: s.status === 'pending' ? 'accepted' : s.status, note: s.review_note ?? '' })}>Traiter</Button>
                </div>
              </div>
            ))}
          </div>
        )}
      </Card>
      <Modal
        open={!!review}
        onClose={() => setReview(null)}
        title={`Suggestion #${review?.s.id}`}
        footer={
          <>
            <Button variant="ghost" onClick={() => setReview(null)}>Annuler</Button>
            <Button busy={busy} onClick={async () => { const r = await run(() => api.post(`/guilds/${guildId}/suggestions/${review!.s.id}/review`, { status: review!.status, note: review!.note.trim() || undefined }), 'Suggestion mise à jour'); if (r) { setReview(null); reload() } }}>Enregistrer</Button>
          </>
        }
      >
        {review && (
          <div className="space-y-4">
            <p className="rounded-xl bg-ink-800 p-3 text-sm text-slate-300">{review.s.content}</p>
            <Field label="Décision"><Select value={review.status} onChange={(v) => setReview({ ...review, status: v as Suggestion['status'] })} options={Object.entries(SUGG_STATUS).map(([value, s]) => ({ value, label: s.label }))} /></Field>
            <Field label="Note (visible sur le message)"><Textarea value={review.note} rows={3} maxLength={1000} onChange={(e) => setReview({ ...review, note: e.target.value })} /></Field>
            <p className="text-xs text-slate-500">Une suggestion acceptée ou refusée n'accepte plus de votes.</p>
          </div>
        )}
      </Modal>
      <SaveBar dirty={cfg.dirty} saving={cfg.saving} onSave={cfg.save} onReset={cfg.reset} />
    </>
  )
}

// ------------------------------------------------------------------ niveaux

function Leaderboard() {
  const { guildId } = useGuild()
  const [page, setPage] = useState(0)
  const { data, error, loading, reload } = useApi<LevelEntry[]>(`/guilds/${guildId}/levels?page=${page}`)
  const [resetUser, setResetUser] = useState<string | null>(null)
  const [resetAll, setResetAll] = useState(false)
  const { busy, run } = useAction()
  return (
    <Card title="Classement" icon={<Award className="h-4 w-4" />} actions={<Button variant="danger" icon={<RotateCcw className="h-4 w-4" />} onClick={() => setResetAll(true)}>Tout réinitialiser</Button>}>
      {error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : loading && !data ? (
        <Spinner />
      ) : !data?.length ? (
        <Empty icon={<TrendingUp className="h-6 w-6" />} title={page ? 'Fin du classement' : 'Aucun membre classé'} />
      ) : (
        <div className="space-y-1">
          {data.map((e, i) => {
            const rank = page * 50 + i + 1
            const pct = Math.min(100, Math.round((e.xp_into_level / Math.max(1, e.xp_for_next)) * 100))
            return (
              <div key={e.user_id} className="flex items-center gap-3 rounded-xl px-2 py-2 hover:bg-white/[0.02]">
                <span className={`w-8 text-center font-bold ${rank === 1 ? 'text-amber-300' : rank === 2 ? 'text-slate-300' : rank === 3 ? 'text-orange-400' : 'text-slate-500'}`}>{rank}</span>
                <div className="w-48 min-w-0"><UserChip id={e.user_id} /></div>
                <Badge tone="violet">Niv. {e.level}</Badge>
                <div className="hidden flex-1 sm:block">
                  <div className="h-2 overflow-hidden rounded-full bg-ink-700"><div className="h-full rounded-full bg-gradient-to-r from-violet-500 to-blue-500" style={{ width: `${pct}%` }} /></div>
                  <p className="mt-0.5 text-[11px] text-slate-500">{e.xp_into_level} / {e.xp_for_next} XP · {e.xp.toLocaleString('fr-FR')} XP au total · {e.messages.toLocaleString('fr-FR')} messages</p>
                </div>
                <Button variant="ghost" onClick={() => setResetUser(e.user_id)} aria-label="Réinitialiser"><RotateCcw className="h-4 w-4" /></Button>
              </div>
            )
          })}
        </div>
      )}
      <div className="mt-3 flex justify-between">
        <Button variant="ghost" disabled={page === 0} onClick={() => setPage((p) => p - 1)}>← Précédent</Button>
        <Button variant="ghost" disabled={(data?.length ?? 0) < 50} onClick={() => setPage((p) => p + 1)}>Suivant →</Button>
      </div>
      <Confirm open={!!resetUser} onClose={() => setResetUser(null)} busy={busy} title="Réinitialiser ce membre ?" message="Son XP et son niveau seront remis à zéro (ses rôles de récompense ne sont pas retirés)." confirmLabel="Réinitialiser" onConfirm={async () => { await run(() => api.del(`/guilds/${guildId}/levels/${resetUser}`), 'Membre réinitialisé'); setResetUser(null); reload() }} />
      <Confirm open={resetAll} onClose={() => setResetAll(false)} busy={busy} title="Réinitialiser tout le classement ?" message="L'XP de tous les membres sera supprimée. Cette action est irréversible." confirmLabel="Tout supprimer" onConfirm={async () => { const r = await run(() => api.del<{ deleted: number }>(`/guilds/${guildId}/levels`)); if (r) toast(`${r.deleted} membre(s) réinitialisé(s)`); setResetAll(false); setPage(0); reload() }} />
    </Card>
  )
}

function Levels() {
  const { draft, update, dirty, saving, save, reset } = useSection('levels')
  if (!draft) return null
  const set = <K extends keyof typeof draft>(k: K, v: (typeof draft)[K]) => update((d) => ({ ...d, [k]: v }))
  return (
    <>
      <Grid>
        <Card title="Gain d'XP" icon={<TrendingUp className="h-4 w-4" />}>
          <div className="space-y-4">
            <Toggle checked={draft.enabled} onChange={(v) => set('enabled', v)} label="Activer les niveaux" />
            <div className="grid grid-cols-3 gap-3">
              <Field label="XP min"><NumberInput value={draft.xp_min} onChange={(v) => set('xp_min', v)} min={1} max={1000} /></Field>
              <Field label="XP max"><NumberInput value={draft.xp_max} onChange={(v) => set('xp_max', v)} min={1} max={1000} /></Field>
              <Field label="Délai"><NumberInput value={draft.cooldown_seconds} onChange={(v) => set('cooldown_seconds', v)} min={0} max={3600} suffix="s" /></Field>
            </div>
            {draft.xp_min > draft.xp_max && <p className="text-xs text-red-300">L'XP minimum doit être inférieure ou égale au maximum.</p>}
            <p className="text-xs text-slate-500">XP requise pour passer du niveau n au suivant : 5n² + 50n + 100.</p>
            <Field label="Salons ignorés"><ChannelMultiSelect value={draft.ignored_channels} onChange={(v) => set('ignored_channels', v)} /></Field>
          </div>
        </Card>
        <Card title="Annonce de niveau">
          <div className="space-y-4">
            <Toggle checked={draft.announce} onChange={(v) => set('announce', v)} label="Annoncer les passages de niveau" />
            <Field label="Salon" hint="Vide = salon du message"><ChannelSelect value={draft.announce_channel} onChange={(v) => set('announce_channel', v)} placeholder="Salon du message" /></Field>
            <Field label="Message"><Textarea value={draft.announce_message} rows={3} maxLength={2000} onChange={(e) => set('announce_message', e.target.value)} /></Field>
            <Variables extra={['{level}']} />
          </div>
        </Card>
      </Grid>
      <Card
        title="Rôles de récompense"
        icon={<Award className="h-4 w-4" />}
        actions={<Button variant="secondary" icon={<Plus className="h-4 w-4" />} disabled={draft.rewards.length >= 50} onClick={() => update((d) => ({ ...d, rewards: [...d.rewards, { level: (d.rewards.at(-1)?.level ?? 0) + 5, role: '' }] }))}>Récompense</Button>}
      >
        {draft.rewards.length === 0 ? (
          <p className="text-sm text-slate-500">Aucune récompense.</p>
        ) : (
          <div className="space-y-2">
            {draft.rewards.map((r, i) => (
              <div key={i} className="grid grid-cols-[8rem_1fr_auto] items-end gap-3">
                <Field label="Niveau"><NumberInput value={r.level} onChange={(v) => update((d) => ({ ...d, rewards: d.rewards.map((x, j) => (j === i ? { ...x, level: v } : x)) }))} min={1} max={1000} /></Field>
                <Field label="Rôle">{r.role ? <div className="flex items-center gap-2 py-2"><RoleName id={r.role} /><Button variant="ghost" onClick={() => update((d) => ({ ...d, rewards: d.rewards.map((x, j) => (j === i ? { ...x, role: '' } : x)) }))}>Changer</Button></div> : <RoleSelect value={null} onChange={(v) => v && update((d) => ({ ...d, rewards: d.rewards.map((x, j) => (j === i ? { ...x, role: v } : x)) }))} placeholder="Choisir un rôle" />}</Field>
                <Button variant="ghost" onClick={() => update((d) => ({ ...d, rewards: d.rewards.filter((_, j) => j !== i) }))} aria-label="Supprimer"><Trash2 className="h-4 w-4" /></Button>
              </div>
            ))}
          </div>
        )}
        {draft.rewards.some((r) => !r.role) && <p className="mt-2 text-xs text-amber-300">Choisissez un rôle pour chaque récompense avant d'enregistrer.</p>}
      </Card>
      <Leaderboard />
      <SaveBar dirty={dirty} saving={saving} onSave={() => { if (!draft.rewards.some((r) => !r.role)) save() }} onReset={reset} />
    </>
  )
}

export default function AutomationsPage() {
  const [tab, setTab] = useState<Tab>('responders')
  return (
    <div className="space-y-6">
      <PageHeader title="Automatisations" description="Réponses automatiques, messages programmés, réactions, suggestions et niveaux" icon={<Workflow className="h-6 w-6" />} />
      <Tabs<Tab>
        value={tab}
        onChange={setTab}
        tabs={[
          { id: 'responders', label: 'Réponses auto', icon: <MessageSquareReply className="h-4 w-4" /> },
          { id: 'scheduled', label: 'Programmés', icon: <CalendarClock className="h-4 w-4" /> },
          { id: 'reactions', label: 'Réactions auto', icon: <SmilePlus className="h-4 w-4" /> },
          { id: 'suggestions', label: 'Suggestions', icon: <Lightbulb className="h-4 w-4" /> },
          { id: 'levels', label: 'Niveaux', icon: <TrendingUp className="h-4 w-4" /> },
        ]}
      />
      {tab === 'responders' && <Responders />}
      {tab === 'scheduled' && <ScheduledMessages />}
      {tab === 'reactions' && <AutoReactions />}
      {tab === 'suggestions' && <Suggestions />}
      {tab === 'levels' && <Levels />}
    </div>
  )
}
