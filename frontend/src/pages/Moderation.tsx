import { Gavel, History, Hammer, Ban, Hash, Settings2, Plus, Trash2, Undo2, Lock, Unlock, Eraser } from 'lucide-react'
import { useState } from 'react'
import { useGuild, useSection } from '../context/GuildContext'
import { ChannelSelect, UserChip, UserSearch } from '../components/pickers'
import { Badge, Button, Card, Confirm, Empty, ErrorBox, Field, Grid, Input, NumberInput, PageHeader, SaveBar, Select, Spinner, Tabs, Textarea, Toggle } from '../components/ui'
import { api, qs } from '../lib/api'
import { fmtDate, fmtDuration, toast, useAction, useApi } from '../lib/hooks'
import type { Sanction, UserInfo } from '../lib/types'

type Tab = 'history' | 'action' | 'bans' | 'channels' | 'settings'

const KIND_LABEL: Record<string, { label: string; tone: 'red' | 'amber' | 'blue' | 'green' | 'violet' | 'slate' }> = {
  ban: { label: 'Ban', tone: 'red' },
  unban: { label: 'Unban', tone: 'green' },
  kick: { label: 'Kick', tone: 'amber' },
  timeout: { label: 'Timeout', tone: 'blue' },
  untimeout: { label: 'Fin timeout', tone: 'green' },
  warn: { label: 'Warn', tone: 'violet' },
  quarantine: { label: 'Quarantaine', tone: 'red' },
}

function History_() {
  const { guildId } = useGuild()
  const [user, setUser] = useState('')
  const [kind, setKind] = useState('')
  const { data, error, loading, reload } = useApi<Sanction[]>(`/guilds/${guildId}/moderation/sanctions${qs({ user, kind, limit: 100 })}`)
  const [revoke, setRevoke] = useState<Sanction | null>(null)
  const { busy, run } = useAction()
  return (
    <Card title="Historique des sanctions" icon={<History className="h-4 w-4" />}>
      <div className="mb-4 grid gap-3 md:grid-cols-3">
        <Input value={user} onChange={(e) => setUser(e.target.value.replace(/\D/g, ''))} placeholder="Filtrer par ID utilisateur" />
        <Select value={kind} onChange={setKind} options={[{ value: '', label: 'Tous les types' }, ...Object.entries(KIND_LABEL).map(([v, k]) => ({ value: v, label: k.label }))]} />
      </div>
      {error ? (
        <ErrorBox message={error} onRetry={reload} />
      ) : loading && !data ? (
        <Spinner />
      ) : !data?.length ? (
        <Empty icon={<Gavel className="h-6 w-6" />} title="Aucune sanction" />
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead className="text-left text-xs uppercase text-slate-500">
              <tr>
                <th className="p-2">#</th>
                <th className="p-2">Type</th>
                <th className="p-2">Membre</th>
                <th className="p-2">Raison</th>
                <th className="p-2">Modérateur</th>
                <th className="p-2">Date</th>
                <th className="p-2" />
              </tr>
            </thead>
            <tbody className="divide-y divide-white/5">
              {data.map((s) => (
                <tr key={s.id} className={s.active ? 'hover:bg-white/[0.02]' : 'opacity-50'}>
                  <td className="p-2 text-slate-500">{s.id}</td>
                  <td className="p-2">
                    <Badge tone={KIND_LABEL[s.kind]?.tone ?? 'slate'}>{KIND_LABEL[s.kind]?.label ?? s.kind}</Badge>
                    {s.duration_secs ? <span className="ml-1 text-xs text-slate-500">{fmtDuration(s.duration_secs)}</span> : null}
                  </td>
                  <td className="p-2"><UserChip id={s.user_id} /></td>
                  <td className="max-w-xs truncate p-2 text-slate-300" title={s.reason}>{s.reason}</td>
                  <td className="p-2">
                    <UserChip id={s.moderator_id} />
                    <span className="ml-1 text-xs text-slate-500">({s.source})</span>
                  </td>
                  <td className="whitespace-nowrap p-2 text-xs text-slate-500">{fmtDate(s.created_at)}</td>
                  <td className="p-2 text-right">
                    {s.active && ['warn', 'ban', 'timeout', 'quarantine'].includes(s.kind) && (
                      <Button variant="ghost" onClick={() => setRevoke(s)} icon={<Undo2 className="h-4 w-4" />}>Révoquer</Button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <Confirm
        open={!!revoke}
        onClose={() => setRevoke(null)}
        busy={busy}
        title={`Révoquer la sanction #${revoke?.id}`}
        message={revoke?.kind === 'ban' ? 'Le membre sera débanni.' : revoke?.kind === 'timeout' ? "L'exclusion temporaire sera levée." : revoke?.kind === 'quarantine' ? 'Le membre sera libéré et ses rôles restaurés.' : "L'avertissement ne comptera plus dans les sanctions progressives."}
        confirmLabel="Révoquer"
        onConfirm={async () => {
          await run(() => api.post(`/guilds/${guildId}/moderation/sanctions/${revoke!.id}/revoke`), 'Sanction révoquée')
          setRevoke(null)
          reload()
        }}
      />
    </Card>
  )
}

function ActionPanel() {
  const { guildId } = useGuild()
  const [target, setTarget] = useState<UserInfo | null>(null)
  const [kind, setKind] = useState('warn')
  const [reason, setReason] = useState('')
  const [duration, setDuration] = useState(60)
  const [days, setDays] = useState(0)
  const [confirm, setConfirm] = useState(false)
  const { busy, run } = useAction()
  const submit = async () => {
    if (!target) return
    const r = await run(
      () => api.post(`/guilds/${guildId}/moderation/action`, { kind, user_id: target.id, reason, duration_minutes: kind === 'timeout' ? duration : undefined, delete_message_days: kind === 'ban' ? days : undefined }),
      'Sanction appliquée',
    )
    setConfirm(false)
    if (r) {
      setReason('')
      setTarget(null)
    }
  }
  return (
    <Card title="Appliquer une sanction" icon={<Hammer className="h-4 w-4" />} description="Les mêmes vérifications que les commandes slash s'appliquent (hiérarchie des rôles, MP au membre, journalisation).">
      <div className="grid gap-4 lg:grid-cols-2">
        <div className="space-y-4">
          <Field label="Membre">{target ? <div className="flex items-center justify-between rounded-xl bg-ink-800 p-3"><UserChip id={target.id} size="md" /><Button variant="ghost" onClick={() => setTarget(null)}>Changer</Button></div> : <UserSearch onSelect={setTarget} />}</Field>
          <Field label="Action">
            <Select
              value={kind}
              onChange={setKind}
              options={[
                { value: 'warn', label: 'Avertissement' },
                { value: 'timeout', label: 'Exclusion temporaire' },
                { value: 'untimeout', label: "Lever l'exclusion" },
                { value: 'kick', label: 'Expulsion' },
                { value: 'ban', label: 'Bannissement' },
                { value: 'unban', label: 'Débannissement' },
              ]}
            />
          </Field>
          {kind === 'timeout' && <Field label="Durée"><NumberInput value={duration} onChange={setDuration} min={1} max={40320} suffix="min" /></Field>}
          {kind === 'ban' && <Field label="Supprimer les messages des derniers"><NumberInput value={days} onChange={setDays} min={0} max={7} suffix="jours" /></Field>}
        </div>
        <div className="space-y-4">
          <Field label="Raison"><Textarea value={reason} onChange={(e) => setReason(e.target.value)} maxLength={500} rows={5} placeholder="Raison visible dans l'historique et envoyée au membre" /></Field>
          <Button className="w-full" disabled={!target} onClick={() => setConfirm(true)} icon={<Gavel className="h-4 w-4" />}>Appliquer</Button>
        </div>
      </div>
      <Confirm open={confirm} onClose={() => setConfirm(false)} busy={busy} onConfirm={submit} title="Confirmer la sanction" message={`Appliquer « ${kind} » à ${target?.display_name ?? ''} ?`} />
    </Card>
  )
}

function Bans() {
  const { guildId } = useGuild()
  const { data, error, loading, reload } = useApi<{ user: { id: string; username: string; avatar: string }; reason: string | null }[]>(`/guilds/${guildId}/moderation/bans`)
  const { busy, run } = useAction()
  const [target, setTarget] = useState<string | null>(null)
  if (error) return <ErrorBox message={error} onRetry={reload} />
  if (loading && !data) return <Spinner />
  return (
    <Card title={`Membres bannis (${data?.length ?? 0})`} icon={<Ban className="h-4 w-4" />}>
      {!data?.length ? (
        <Empty icon={<Ban className="h-6 w-6" />} title="Aucun membre banni" />
      ) : (
        <div className="divide-y divide-white/5">
          {data.map((b) => (
            <div key={b.user.id} className="flex items-center justify-between gap-3 py-2.5">
              <div className="flex items-center gap-3">
                <img src={b.user.avatar} alt="" className="h-8 w-8 rounded-full" />
                <div>
                  <p className="text-sm text-slate-100">{b.user.username} <span className="text-xs text-slate-500">{b.user.id}</span></p>
                  <p className="text-xs text-slate-400">{b.reason ?? 'Aucune raison'}</p>
                </div>
              </div>
              <Button variant="secondary" onClick={() => setTarget(b.user.id)}>Débannir</Button>
            </div>
          ))}
        </div>
      )}
      <Confirm
        open={!!target}
        onClose={() => setTarget(null)}
        busy={busy}
        danger={false}
        title="Débannir ?"
        message="L'utilisateur pourra rejoindre à nouveau le serveur."
        confirmLabel="Débannir"
        onConfirm={async () => {
          await run(() => api.post(`/guilds/${guildId}/moderation/action`, { kind: 'unban', user_id: target, reason: 'Débanni depuis le dashboard' }), 'Utilisateur débanni')
          setTarget(null)
          reload()
        }}
      />
    </Card>
  )
}

function Channels() {
  const { guildId } = useGuild()
  const [channel, setChannel] = useState<string | null>(null)
  const [amount, setAmount] = useState(20)
  const [userId, setUserId] = useState('')
  const { busy, run } = useAction()
  return (
    <Grid>
      <Card title="Verrouillage de salon" icon={<Lock className="h-4 w-4" />} description="Empêche @everyone d'écrire (les autres permissions sont conservées).">
        <div className="space-y-3">
          <Field label="Salon"><ChannelSelect value={channel} onChange={setChannel} placeholder="Choisir un salon" /></Field>
          <div className="flex gap-2">
            <Button variant="danger" disabled={!channel} busy={busy} icon={<Lock className="h-4 w-4" />} onClick={() => run(() => api.post(`/guilds/${guildId}/moderation/channels/${channel}/lock`, { locked: true }), 'Salon verrouillé')}>Verrouiller</Button>
            <Button variant="secondary" disabled={!channel} busy={busy} icon={<Unlock className="h-4 w-4" />} onClick={() => run(() => api.post(`/guilds/${guildId}/moderation/channels/${channel}/lock`, { locked: false }), 'Salon déverrouillé')}>Déverrouiller</Button>
          </div>
        </div>
      </Card>
      <Card title="Purge de messages" icon={<Eraser className="h-4 w-4" />} description="Supprime les messages récents (moins de 14 jours).">
        <div className="space-y-3">
          <Field label="Salon"><ChannelSelect value={channel} onChange={setChannel} placeholder="Choisir un salon" /></Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Nombre"><NumberInput value={amount} onChange={setAmount} min={1} max={100} /></Field>
            <Field label="Uniquement l'utilisateur (ID)"><Input value={userId} onChange={(e) => setUserId(e.target.value.replace(/\D/g, ''))} placeholder="optionnel" /></Field>
          </div>
          <Button
            variant="danger"
            disabled={!channel}
            busy={busy}
            icon={<Trash2 className="h-4 w-4" />}
            onClick={async () => {
              const r = await run(() => api.post<{ deleted: number }>(`/guilds/${guildId}/moderation/channels/${channel}/purge`, { amount, user_id: userId || undefined }))
              if (r) toast(`${r.deleted} message(s) supprimé(s)`)
            }}
          >
            Purger
          </Button>
        </div>
      </Card>
    </Grid>
  )
}

function SettingsPanel() {
  const { draft, update, dirty, saving, save, reset } = useSection('moderation')
  if (!draft) return null
  return (
    <>
      <Grid>
        <Card title="Permissions" icon={<Settings2 className="h-4 w-4" />}>
          <div className="space-y-4">
            <p className="text-sm text-slate-400">Les commandes et le panel sont réservés au créateur du serveur et aux administrateurs.</p>
            <Toggle checked={draft.dm_users} onChange={(v) => update((d) => ({ ...d, dm_users: v }))} label="Prévenir le membre en MP" description="Raison et durée envoyées avant la sanction" />
            <Field label="Expiration des avertissements" hint="0 = jamais"><NumberInput value={draft.warn_expiry_days} min={0} max={3650} suffix="jours" onChange={(v) => update((d) => ({ ...d, warn_expiry_days: v }))} /></Field>
          </div>
        </Card>
        <Card
          title="Sanctions progressives"
          description="Appliquées automatiquement quand un membre atteint un nombre d'avertissements actifs."
          actions={
            <Button variant="secondary" icon={<Plus className="h-4 w-4" />} disabled={draft.progressive.length >= 10} onClick={() => update((d) => ({ ...d, progressive: [...d.progressive, { warns: (d.progressive.at(-1)?.warns ?? 0) + 1, action: 'timeout', duration_minutes: 60 }] }))}>
              Palier
            </Button>
          }
        >
          <div className="space-y-2">
            {draft.progressive.length === 0 && <p className="text-sm text-slate-500">Aucun palier.</p>}
            {draft.progressive.map((p, i) => (
              <div key={i} className="grid grid-cols-[1fr_1.4fr_1fr_auto] items-end gap-2 rounded-xl bg-ink-800/60 p-2">
                <Field label="Warns"><NumberInput value={p.warns} min={1} max={100} onChange={(v) => update((d) => ({ ...d, progressive: d.progressive.map((x, j) => (j === i ? { ...x, warns: v } : x)) }))} /></Field>
                <Field label="Action">
                  <Select value={p.action} onChange={(v) => update((d) => ({ ...d, progressive: d.progressive.map((x, j) => (j === i ? { ...x, action: v as typeof x.action } : x)) }))} options={[{ value: 'timeout', label: 'Timeout' }, { value: 'kick', label: 'Kick' }, { value: 'ban', label: 'Ban' }]} />
                </Field>
                <Field label="Durée">
                  {p.action === 'timeout' ? <NumberInput value={p.duration_minutes} min={1} max={40320} suffix="min" onChange={(v) => update((d) => ({ ...d, progressive: d.progressive.map((x, j) => (j === i ? { ...x, duration_minutes: v } : x)) }))} /> : <div className="py-2 text-xs text-slate-500">—</div>}
                </Field>
                <Button variant="ghost" onClick={() => update((d) => ({ ...d, progressive: d.progressive.filter((_, j) => j !== i) }))} aria-label="Supprimer"><Trash2 className="h-4 w-4" /></Button>
              </div>
            ))}
          </div>
        </Card>
      </Grid>
      <SaveBar dirty={dirty} saving={saving} onSave={save} onReset={reset} />
    </>
  )
}

export default function ModerationPage() {
  const [tab, setTab] = useState<Tab>('history')
  return (
    <div className="space-y-6">
      <PageHeader title="Modération" description="Sanctions, historique, bannissements et paramètres" icon={<Gavel className="h-6 w-6" />} />
      <Tabs<Tab>
        value={tab}
        onChange={setTab}
        tabs={[
          { id: 'history', label: 'Historique', icon: <History className="h-4 w-4" /> },
          { id: 'action', label: 'Sanctionner', icon: <Hammer className="h-4 w-4" /> },
          { id: 'bans', label: 'Bannis', icon: <Ban className="h-4 w-4" /> },
          { id: 'channels', label: 'Salons', icon: <Hash className="h-4 w-4" /> },
          { id: 'settings', label: 'Paramètres', icon: <Settings2 className="h-4 w-4" /> },
        ]}
      />
      {tab === 'history' && <History_ />}
      {tab === 'action' && <ActionPanel />}
      {tab === 'bans' && <Bans />}
      {tab === 'channels' && <Channels />}
      {tab === 'settings' && <SettingsPanel />}
    </div>
  )
}
