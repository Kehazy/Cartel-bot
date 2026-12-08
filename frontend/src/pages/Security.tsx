import { Sparkles, Shield, ShieldAlert, Users, MessageSquareWarning, Bomb, ListChecks, Bug, Lock, Unlock, UserX, Siren } from 'lucide-react'
import { useState } from 'react'
import { useGuild, useSection } from '../context/GuildContext'
import { ChannelMultiSelect, ChannelName, RoleMultiSelect, RoleSelect, UserChip, UserListEditor } from '../components/pickers'
import { Badge, Button, Card, Confirm, Empty, Field, Grid, Input, Modal, NumberInput, PageHeader, SaveBar, Select, Spinner, Tabs, TagInput, Toggle } from '../components/ui'
import { api } from '../lib/api'
import { fmtDate, fmtRelative, toast, useAction, useApi } from '../lib/hooks'
import type { HoneypotHit, Lockdown, Quarantine, SecurityAction, SetupResult } from '../lib/types'

const ACTIONS: { value: SecurityAction; label: string }[] = [
  { value: 'alert', label: 'Alerte uniquement' },
  { value: 'timeout', label: 'Exclusion temporaire' },
  { value: 'quarantine', label: 'Quarantaine' },
  { value: 'kick', label: 'Expulsion' },
]

function ActionSelect({ value, onChange, allowKick = true }: { value: SecurityAction; onChange: (v: SecurityAction) => void; allowKick?: boolean }) {
  return <Select value={value} onChange={(v) => onChange(v as SecurityAction)} options={ACTIONS.filter((a) => allowKick || a.value !== 'kick')} />
}

type Tab = 'raid' | 'messages' | 'nuke' | 'lists' | 'honeypot' | 'quarantine'

interface Status {
  lockdown: Lockdown | null
  raid_active: boolean
  quarantined: number
  security_events_24h: number
  phishing_domains: number
}

function StatusBar() {
  const { guildId } = useGuild()
  const { data, reload } = useApi<Status>(`/guilds/${guildId}/security/status`)
  const [open, setOpen] = useState(false)
  const [minutes, setMinutes] = useState(15)
  const [reason, setReason] = useState('')
  const { busy, run } = useAction()
  if (!data) return null
  const active = !!data.lockdown
  const toggle = async (on: boolean) => {
    await run(() => api.post(`/guilds/${guildId}/security/lockdown`, { active: on, minutes, reason: reason || undefined }), on ? 'Lockdown activé' : 'Lockdown levé')
    setOpen(false)
    reload()
  }
  return (
    <>
      <div className="grid gap-4 md:grid-cols-4">
        <Card className={active ? 'border-red-500/50 md:col-span-2' : 'md:col-span-2'}>
          <div className="flex items-center justify-between gap-4">
            <div className="flex items-center gap-3">
              <div className={active ? 'animate-pulse-glow rounded-xl bg-red-500/20 p-3 text-red-300' : 'rounded-xl bg-emerald-500/15 p-3 text-emerald-300'}>
                {active ? <Lock className="h-5 w-5" /> : <Unlock className="h-5 w-5" />}
              </div>
              <div>
                <p className="font-semibold text-white">{active ? 'Lockdown actif' : 'Serveur ouvert'}</p>
                <p className="text-xs text-slate-400">
                  {active ? `${data.lockdown!.reason} · ${data.lockdown!.ends_at ? `fin ${fmtRelative(data.lockdown!.ends_at)}` : 'levée manuelle'}` : data.raid_active ? '⚠️ Raid détecté récemment' : 'Aucune menace active'}
                </p>
              </div>
            </div>
            {active ? (
              <Button variant="secondary" busy={busy} onClick={() => toggle(false)} icon={<Unlock className="h-4 w-4" />}>
                Lever
              </Button>
            ) : (
              <Button variant="danger" onClick={() => setOpen(true)} icon={<Lock className="h-4 w-4" />}>
                Lockdown
              </Button>
            )}
          </div>
        </Card>
        <Card>
          <p className="text-xs uppercase tracking-wide text-slate-400">Alertes (24 h)</p>
          <p className="mt-1 text-2xl font-bold text-white">{data.security_events_24h}</p>
        </Card>
        <Card>
          <p className="text-xs uppercase tracking-wide text-slate-400">En quarantaine</p>
          <p className="mt-1 text-2xl font-bold text-white">{data.quarantined}</p>
        </Card>
      </div>
      <Modal
        open={open}
        onClose={() => setOpen(false)}
        title="Activer le lockdown"
        footer={
          <>
            <Button variant="ghost" onClick={() => setOpen(false)}>Annuler</Button>
            <Button variant="danger" busy={busy} onClick={() => toggle(true)}>Activer</Button>
          </>
        }
      >
        <p className="text-sm text-slate-300">Le niveau de vérification sera relevé et les salons configurés seront verrouillés. Tout sera restauré à la levée.</p>
        <Field label="Durée" hint="0 = jusqu'à levée manuelle">
          <NumberInput value={minutes} onChange={setMinutes} min={0} max={10080} suffix="min" />
        </Field>
        <Field label="Raison">
          <Input value={reason} onChange={(e) => setReason(e.target.value)} maxLength={300} placeholder="Raid en cours…" />
        </Field>
      </Modal>
    </>
  )
}

function HoneypotHits() {
  const { guildId } = useGuild()
  const { data, loading } = useApi<HoneypotHit[]>(`/guilds/${guildId}/security/honeypot`)
  if (loading && !data) return <Spinner />
  if (!data?.length) return <Empty icon={<Bug className="h-6 w-6" />} title="Aucune interaction détectée">Les interactions avec les salons pièges apparaîtront ici.</Empty>
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-sm">
        <thead className="text-left text-xs uppercase text-slate-500">
          <tr>
            <th className="p-2">Membre</th>
            <th className="p-2">Salon</th>
            <th className="p-2">Score</th>
            <th className="p-2">Signaux</th>
            <th className="p-2">Action</th>
            <th className="p-2">Date</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-white/5">
          {data.map((h) => (
            <tr key={h.id} className="hover:bg-white/[0.02]">
              <td className="p-2"><UserChip id={h.user_id} /></td>
              <td className="p-2"><ChannelName id={h.channel_id} /></td>
              <td className="p-2"><Badge tone={h.score >= 3 ? 'red' : 'amber'}>+{h.score}</Badge></td>
              <td className="max-w-xs p-2 text-xs text-slate-400">{(JSON.parse(h.signals || '[]') as string[]).join(', ')}</td>
              <td className="p-2 text-xs">{h.action_taken}</td>
              <td className="p-2 text-xs text-slate-500">{fmtDate(h.created_at)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function Quarantines() {
  const { guildId } = useGuild()
  const { data, loading, reload } = useApi<Quarantine[]>(`/guilds/${guildId}/security/quarantines`)
  const [target, setTarget] = useState<string | null>(null)
  const { busy, run } = useAction()
  if (loading && !data) return <Spinner />
  if (!data?.length) return <Empty icon={<UserX className="h-6 w-6" />} title="Personne en quarantaine" />
  return (
    <>
      <div className="divide-y divide-white/5">
        {data.map((q) => (
          <div key={q.user_id} className="flex flex-wrap items-center justify-between gap-3 py-3">
            <div>
              <UserChip id={q.user_id} size="md" />
              <p className="mt-1 text-xs text-slate-400">{q.reason} · {fmtDate(q.created_at)} · {(JSON.parse(q.previous_roles || '[]') as string[]).length} rôle(s) sauvegardé(s)</p>
            </div>
            <Button variant="secondary" onClick={() => setTarget(q.user_id)}>Libérer et restaurer les rôles</Button>
          </div>
        ))}
      </div>
      <Confirm
        open={!!target}
        onClose={() => setTarget(null)}
        busy={busy}
        danger={false}
        title="Libérer ce membre ?"
        message="Le rôle de quarantaine sera retiré et ses anciens rôles restaurés."
        confirmLabel="Libérer"
        onConfirm={async () => {
          await run(() => api.post(`/guilds/${guildId}/security/quarantines/${target}/release`), 'Membre libéré')
          setTarget(null)
          reload()
        }}
      />
    </>
  )
}

function Recommended({ dirty }: { dirty: boolean }) {
  const { guildId, replaceConfig } = useGuild()
  const { busy, run } = useAction()
  const [open, setOpen] = useState(false)
  const [steps, setSteps] = useState<string[] | null>(null)
  return (
    <>
      <div className="flex flex-wrap items-center gap-3 rounded-2xl border border-violet-500/30 bg-gradient-to-r from-violet-600/15 to-blue-600/10 p-4">
        <Sparkles className="h-6 w-6 text-violet-300" />
        <div className="min-w-0 flex-1">
          <p className="font-medium text-white">Sécurité recommandée</p>
          <p className="text-sm text-slate-400">Anti-raid, anti-spam, anti-phishing, anti-nuke et honeypot en un clic, avec rôle de quarantaine, salon-piège et salon d'alertes.</p>
        </div>
        <Button busy={busy} disabled={dirty} title={dirty ? 'Enregistrez d’abord vos modifications' : undefined} icon={<Sparkles className="h-4 w-4" />} onClick={() => setOpen(true)}>
          Appliquer
        </Button>
      </div>
      <Modal
        open={open}
        onClose={() => setOpen(false)}
        title="Appliquer la sécurité recommandée ?"
        footer={
          <>
            <Button variant="ghost" onClick={() => setOpen(false)}>Annuler</Button>
            <Button
              busy={busy}
              onClick={async () => {
                const r = await run(() => api.post<SetupResult>(`/guilds/${guildId}/security/recommended`), 'Sécurité recommandée appliquée')
                if (r) {
                  replaceConfig(r.config)
                  setSteps(r.steps)
                  setOpen(false)
                }
              }}
            >
              Appliquer
            </Button>
          </>
        }
      >
        <ul className="list-inside list-disc space-y-1.5 text-sm text-slate-300">
          <li>Création (si absents) du rôle <b>🔒 Quarantaine</b>, isolé de tous les salons, et d'un salon de quarantaine</li>
          <li>Salon privé <b>🛡️・sécurité</b> pour les alertes (admins uniquement)</li>
          <li>Salon-piège <b>🚫・ne-pas-écrire</b> avec un avertissement : tout message y est supprimé et son auteur <b>expulsé immédiatement</b> (admins et liste blanche exemptés)</li>
          <li>Anti-raid : 8 arrivées en 10 s → quarantaine des nouveaux + lockdown automatique de 15 min</li>
          <li>Anti-spam, anti-flood, anti-mentions, anti-phishing, anti-invitations, anti-webhooks</li>
          <li>Anti-nuke : retrait des rôles de l'auteur + lockdown en cas de destruction en série</li>
        </ul>
        <p className="mt-3 text-xs text-slate-500">Aucun bannissement automatique. Le propriétaire, la liste blanche et le bot ne sont jamais sanctionnés. Tous les réglages restent modifiables ensuite.</p>
      </Modal>
      <Modal open={!!steps} onClose={() => setSteps(null)} title="Sécurité activée 🛡️">
        <ul className="list-inside list-disc space-y-1 text-sm text-slate-300">{steps?.map((x) => <li key={x}>{x.replace(/<#(\d+)>/g, '#$1')}</li>)}</ul>
      </Modal>
    </>
  )
}

function HoneypotActions({ strict, dirty, hasChannels, onStrict }: { strict: boolean; dirty: boolean; hasChannels: boolean; onStrict: () => void }) {
  const { guildId } = useGuild()
  const { busy, run } = useAction()
  return (
    <Card>
      <div className="flex flex-wrap items-center gap-3">
        <Bug className="h-5 w-5 text-red-300" />
        <div className="min-w-0 flex-1">
          <p className="font-medium text-white">{strict ? 'Mode strict actif : message supprimé + expulsion immédiate' : 'Mode strict'}</p>
          <p className="text-sm text-slate-400">Tout message dans le salon piège est supprimé et son auteur expulsé immédiatement. Publiez ensuite l’avertissement pour prévenir les membres.</p>
        </div>
        {!strict && <Button variant="danger" onClick={onStrict}>Activer le mode strict</Button>}
        <Button
          variant="secondary"
          busy={busy}
          disabled={dirty || !hasChannels}
          title={dirty ? 'Enregistrez d’abord vos modifications' : !hasChannels ? 'Choisissez au moins un salon piège' : undefined}
          onClick={async () => {
            const r = await run(() => api.post<{ sent: number }>(`/guilds/${guildId}/security/honeypot/warning`))
            if (r) toast(`Avertissement publié dans ${r.sent} salon(s)`)
          }}
        >
          Publier l’avertissement
        </Button>
      </div>
    </Card>
  )
}

export default function SecurityPage() {
  const sec = useSection('security')
  const hp = useSection('honeypot')
  const [tab, setTab] = useState<Tab>('raid')
  const s = sec.draft
  const h = hp.draft
  if (!s || !h) return <Spinner />
  const set = sec.update
  return (
    <div className="space-y-6">
      <PageHeader
        title="Sécurité"
        description="Anti-raid, anti-spam, anti-nuke, honeypot et quarantaine"
        icon={<Shield className="h-6 w-6" />}
        actions={<Toggle checked={s.enabled} onChange={(v) => set((d) => ({ ...d, enabled: v }))} label={s.enabled ? 'Protection activée' : 'Protection désactivée'} />}
      />
      <StatusBar />
      <Recommended dirty={sec.dirty || hp.dirty} />
      {!s.enabled && <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-sm text-amber-200">La protection est désactivée : aucune règle ci-dessous n'est appliquée (le honeypot reste indépendant).</div>}
      <Tabs<Tab>
        value={tab}
        onChange={setTab}
        tabs={[
          { id: 'raid', label: 'Anti-raid', icon: <Siren className="h-4 w-4" /> },
          { id: 'messages', label: 'Messages', icon: <MessageSquareWarning className="h-4 w-4" /> },
          { id: 'nuke', label: 'Anti-nuke', icon: <Bomb className="h-4 w-4" /> },
          { id: 'lists', label: 'Listes & rôles', icon: <ListChecks className="h-4 w-4" /> },
          { id: 'honeypot', label: 'Honeypot', icon: <Bug className="h-4 w-4" /> },
          { id: 'quarantine', label: 'Quarantaine', icon: <UserX className="h-4 w-4" /> },
        ]}
      />

      {tab === 'raid' && (
        <Grid>
          <Card title="Arrivées massives" icon={<Users className="h-4 w-4" />} description="Déclenche le mode raid si trop de membres arrivent en peu de temps.">
            <div className="space-y-3">
              <Toggle checked={s.join_raid.enabled} onChange={(v) => set((d) => ({ ...d, join_raid: { ...d.join_raid, enabled: v } }))} label="Activer la détection" />
              <div className="grid grid-cols-2 gap-3">
                <Field label="Arrivées"><NumberInput value={s.join_raid.joins} min={2} max={500} onChange={(v) => set((d) => ({ ...d, join_raid: { ...d.join_raid, joins: v } }))} /></Field>
                <Field label="En"><NumberInput value={s.join_raid.seconds} min={1} max={600} suffix="sec" onChange={(v) => set((d) => ({ ...d, join_raid: { ...d.join_raid, seconds: v } }))} /></Field>
              </div>
              <Field label="Action sur les arrivants pendant le raid" hint="Jamais de bannissement automatique.">
                <ActionSelect value={s.join_raid.action} onChange={(v) => set((d) => ({ ...d, join_raid: { ...d.join_raid, action: v } }))} />
              </Field>
              <Toggle checked={s.join_raid.auto_lockdown} onChange={(v) => set((d) => ({ ...d, join_raid: { ...d.join_raid, auto_lockdown: v } }))} label="Lockdown automatique" description="Active le lockdown dès qu'un raid est détecté" />
            </div>
          </Card>
          <Card title="Comptes suspects" icon={<ShieldAlert className="h-4 w-4" />} description="Comptes créés récemment (souvent utilisés pour les raids).">
            <div className="space-y-3">
              <Toggle checked={s.account_age.enabled} onChange={(v) => set((d) => ({ ...d, account_age: { ...d.account_age, enabled: v } }))} label="Activer" />
              <Field label="Âge minimum du compte"><NumberInput value={s.account_age.min_days} min={0} max={365} suffix="jours" onChange={(v) => set((d) => ({ ...d, account_age: { ...d.account_age, min_days: v } }))} /></Field>
              <Toggle checked={s.account_age.flag_default_avatar} onChange={(v) => set((d) => ({ ...d, account_age: { ...d.account_age, flag_default_avatar: v } }))} label="Signaler l'absence d'avatar" />
              <Field label="Action"><ActionSelect value={s.account_age.action} onChange={(v) => set((d) => ({ ...d, account_age: { ...d.account_age, action: v } }))} /></Field>
            </div>
          </Card>
          <Card title="Bots non autorisés" description="Expulse automatiquement les bots ajoutés sans autorisation.">
            <div className="space-y-3">
              <Toggle checked={s.anti_bot.enabled} onChange={(v) => set((d) => ({ ...d, anti_bot: { ...d.anti_bot, enabled: v } }))} label="Activer" />
              <Toggle checked={s.anti_bot.punish_adder} onChange={(v) => set((d) => ({ ...d, anti_bot: { ...d.anti_bot, punish_adder: v } }))} label="Sanctionner la personne qui l'a ajouté" description="Applique l'action anti-nuke à l'auteur" />
              <Field label="Bots autorisés (ID)"><UserListEditor value={s.anti_bot.allowed_bots} onChange={(v) => set((d) => ({ ...d, anti_bot: { ...d.anti_bot, allowed_bots: v } }))} /></Field>
            </div>
          </Card>
          <Card title="Lockdown" icon={<Lock className="h-4 w-4" />} description="Comportement du mode lockdown (manuel ou automatique).">
            <div className="space-y-3">
              <Field label="Durée par défaut"><NumberInput value={s.lockdown.duration_minutes} min={1} max={10080} suffix="min" onChange={(v) => set((d) => ({ ...d, lockdown: { ...d.lockdown, duration_minutes: v } }))} /></Field>
              <Toggle checked={s.lockdown.raise_verification} onChange={(v) => set((d) => ({ ...d, lockdown: { ...d.lockdown, raise_verification: v } }))} label="Relever le niveau de vérification" />
              <Field label="Action sur les nouveaux arrivants"><ActionSelect value={s.lockdown.action_on_join} onChange={(v) => set((d) => ({ ...d, lockdown: { ...d.lockdown, action_on_join: v } }))} /></Field>
              <Field label="Salons à verrouiller"><ChannelMultiSelect value={s.lockdown.lock_channels} onChange={(v) => set((d) => ({ ...d, lockdown: { ...d.lockdown, lock_channels: v } }))} /></Field>
            </div>
          </Card>
        </Grid>
      )}

      {tab === 'messages' && (
        <Grid>
          <Card title="Anti-spam" description="Trop de messages en peu de temps.">
            <div className="space-y-3">
              <Toggle checked={s.anti_spam.enabled} onChange={(v) => set((d) => ({ ...d, anti_spam: { ...d.anti_spam, enabled: v } }))} label="Activer" />
              <div className="grid grid-cols-2 gap-3">
                <Field label="Messages max"><NumberInput value={s.anti_spam.max_messages} min={2} max={100} onChange={(v) => set((d) => ({ ...d, anti_spam: { ...d.anti_spam, max_messages: v } }))} /></Field>
                <Field label="En"><NumberInput value={s.anti_spam.seconds} min={1} max={120} suffix="sec" onChange={(v) => set((d) => ({ ...d, anti_spam: { ...d.anti_spam, seconds: v } }))} /></Field>
              </div>
              <Field label="Action"><ActionSelect value={s.anti_spam.action} onChange={(v) => set((d) => ({ ...d, anti_spam: { ...d.anti_spam, action: v } }))} /></Field>
            </div>
          </Card>
          <Card title="Anti-flood" description="Messages identiques répétés ou messages très longs.">
            <div className="space-y-3">
              <Toggle checked={s.anti_flood.enabled} onChange={(v) => set((d) => ({ ...d, anti_flood: { ...d.anti_flood, enabled: v } }))} label="Activer" />
              <div className="grid grid-cols-3 gap-3">
                <Field label="Doublons"><NumberInput value={s.anti_flood.max_duplicates} min={2} max={50} onChange={(v) => set((d) => ({ ...d, anti_flood: { ...d.anti_flood, max_duplicates: v } }))} /></Field>
                <Field label="En"><NumberInput value={s.anti_flood.seconds} min={1} max={600} suffix="s" onChange={(v) => set((d) => ({ ...d, anti_flood: { ...d.anti_flood, seconds: v } }))} /></Field>
                <Field label="Lignes max"><NumberInput value={s.anti_flood.max_lines} min={5} max={500} onChange={(v) => set((d) => ({ ...d, anti_flood: { ...d.anti_flood, max_lines: v } }))} /></Field>
              </div>
              <Field label="Action"><ActionSelect value={s.anti_flood.action} onChange={(v) => set((d) => ({ ...d, anti_flood: { ...d.anti_flood, action: v } }))} /></Field>
            </div>
          </Card>
          <Card title="Anti-mention massive">
            <div className="space-y-3">
              <Toggle checked={s.anti_mention.enabled} onChange={(v) => set((d) => ({ ...d, anti_mention: { ...d.anti_mention, enabled: v } }))} label="Activer" />
              <Field label="Mentions max par message"><NumberInput value={s.anti_mention.max_mentions} min={2} max={100} onChange={(v) => set((d) => ({ ...d, anti_mention: { ...d.anti_mention, max_mentions: v } }))} /></Field>
              <Field label="Action"><ActionSelect value={s.anti_mention.action} onChange={(v) => set((d) => ({ ...d, anti_mention: { ...d.anti_mention, action: v } }))} /></Field>
            </div>
          </Card>
          <Card title="Anti-phishing & liens malveillants" description="Liste de domaines + heuristiques (imitations de Discord/Steam, punycode, IP, traceurs).">
            <div className="space-y-3">
              <Toggle checked={s.anti_phishing.enabled} onChange={(v) => set((d) => ({ ...d, anti_phishing: { ...d.anti_phishing, enabled: v } }))} label="Activer" />
              <Toggle checked={s.anti_phishing.heuristics} onChange={(v) => set((d) => ({ ...d, anti_phishing: { ...d.anti_phishing, heuristics: v } }))} label="Heuristiques intelligentes" />
              <Field label="Domaines bloqués supplémentaires"><TagInput value={s.anti_phishing.extra_domains} onChange={(v) => set((d) => ({ ...d, anti_phishing: { ...d.anti_phishing, extra_domains: v.map((x) => x.toLowerCase()) } }))} placeholder="exemple-arnaque.com" /></Field>
              <Field label="Action"><ActionSelect value={s.anti_phishing.action} onChange={(v) => set((d) => ({ ...d, anti_phishing: { ...d.anti_phishing, action: v } }))} /></Field>
            </div>
          </Card>
          <Card title="Invitations Discord suspectes" description="Invitations vers d'autres serveurs (les invitations sont vérifiées auprès de Discord).">
            <div className="space-y-3">
              <Toggle checked={s.anti_invite.enabled} onChange={(v) => set((d) => ({ ...d, anti_invite: { ...d.anti_invite, enabled: v } }))} label="Activer" />
              <Toggle checked={s.anti_invite.allow_own_server} onChange={(v) => set((d) => ({ ...d, anti_invite: { ...d.anti_invite, allow_own_server: v } }))} label="Autoriser les invitations de ce serveur" />
              <Field label="Action"><ActionSelect value={s.anti_invite.action} onChange={(v) => set((d) => ({ ...d, anti_invite: { ...d.anti_invite, action: v } }))} /></Field>
            </div>
          </Card>
          <Card title="Sanctions de sécurité">
            <Field label="Durée des exclusions temporaires"><NumberInput value={s.timeout_minutes} min={1} max={40320} suffix="min" onChange={(v) => set((d) => ({ ...d, timeout_minutes: v }))} /></Field>
            <p className="mt-3 text-xs text-slate-500">Un même membre n'est jamais sanctionné deux fois en 30 secondes. Les membres de la liste blanche et le propriétaire sont toujours exemptés.</p>
          </Card>
        </Grid>
      )}

      {tab === 'nuke' && (
        <Grid>
          <Card title="Anti-nuke" icon={<Bomb className="h-4 w-4" />} description="Détecte les actions destructrices en série d'un même membre (via le journal d'audit).">
            <div className="space-y-3">
              <Toggle checked={s.anti_nuke.enabled} onChange={(v) => set((d) => ({ ...d, anti_nuke: { ...d.anti_nuke, enabled: v } }))} label="Activer" />
              <Field label="Fenêtre d'analyse"><NumberInput value={s.anti_nuke.seconds} min={5} max={3600} suffix="sec" onChange={(v) => set((d) => ({ ...d, anti_nuke: { ...d.anti_nuke, seconds: v } }))} /></Field>
              <div className="grid grid-cols-2 gap-3">
                {(
                  [
                    ['channel_delete', 'Salons supprimés'],
                    ['channel_create', 'Salons créés'],
                    ['role_delete', 'Rôles supprimés'],
                    ['role_create', 'Rôles créés'],
                    ['bans', 'Bannissements'],
                    ['kicks', 'Expulsions'],
                    ['guild_updates', 'Modifs du serveur'],
                  ] as const
                ).map(([k, label]) => (
                  <Field key={k} label={label}><NumberInput value={s.anti_nuke[k]} min={1} max={100} onChange={(v) => set((d) => ({ ...d, anti_nuke: { ...d.anti_nuke, [k]: v } }))} /></Field>
                ))}
              </div>
              <Field label="Action sur l'auteur">
                <Select value={s.anti_nuke.action} onChange={(v) => set((d) => ({ ...d, anti_nuke: { ...d.anti_nuke, action: v as typeof d.anti_nuke.action } }))} options={[{ value: 'alert', label: 'Alerte uniquement' }, { value: 'strip_roles', label: 'Retirer ses rôles (recommandé)' }, { value: 'kick', label: 'Expulsion' }]} />
              </Field>
              <Toggle checked={s.anti_nuke.trigger_lockdown} onChange={(v) => set((d) => ({ ...d, anti_nuke: { ...d.anti_nuke, trigger_lockdown: v } }))} label="Déclencher le lockdown" />
            </div>
          </Card>
          <Card title="Anti-webhook abusif" description="Création massive de webhooks ou spam envoyé par webhook.">
            <div className="space-y-3">
              <Toggle checked={s.anti_webhook.enabled} onChange={(v) => set((d) => ({ ...d, anti_webhook: { ...d.anti_webhook, enabled: v } }))} label="Activer" />
              <Field label="Créations max par minute"><NumberInput value={s.anti_webhook.max_creations} min={1} max={50} onChange={(v) => set((d) => ({ ...d, anti_webhook: { ...d.anti_webhook, max_creations: v } }))} /></Field>
              <div className="grid grid-cols-2 gap-3">
                <Field label="Messages max"><NumberInput value={s.anti_webhook.max_messages} min={2} max={200} onChange={(v) => set((d) => ({ ...d, anti_webhook: { ...d.anti_webhook, max_messages: v } }))} /></Field>
                <Field label="En"><NumberInput value={s.anti_webhook.seconds} min={1} max={300} suffix="sec" onChange={(v) => set((d) => ({ ...d, anti_webhook: { ...d.anti_webhook, seconds: v } }))} /></Field>
              </div>
              <p className="text-xs text-slate-500">Le webhook abusif est supprimé automatiquement et une alerte est envoyée.</p>
            </div>
          </Card>
        </Grid>
      )}

      {tab === 'lists' && (
        <Grid>
          <Card title="Liste blanche" description="Membres et rôles jamais sanctionnés par les protections automatiques.">
            <div className="space-y-4">
              <Field label="Membres"><UserListEditor value={s.whitelist_users} onChange={(v) => set((d) => ({ ...d, whitelist_users: v }))} /></Field>
              <Field label="Rôles de confiance"><RoleMultiSelect value={s.whitelist_roles} onChange={(v) => set((d) => ({ ...d, whitelist_roles: v }))} /></Field>
            </div>
          </Card>
          <Card title="Liste noire" description="Utilisateurs refusés automatiquement à leur arrivée sur le serveur.">
            <div className="space-y-4">
              <Field label="Utilisateurs"><UserListEditor value={s.blacklist_users} onChange={(v) => set((d) => ({ ...d, blacklist_users: v }))} /></Field>
              <Field label="Action à l'arrivée">
                <Select value={s.blacklist_action} onChange={(v) => set((d) => ({ ...d, blacklist_action: v as 'kick' | 'ban' }))} options={[{ value: 'kick', label: 'Expulsion' }, { value: 'ban', label: 'Bannissement' }]} />
              </Field>
            </div>
          </Card>
          <Card title="Rôles de sécurité">
            <div className="space-y-4">
              <Field label="Rôle de quarantaine" hint="Créez un rôle sans accès aux salons (sauf éventuellement un salon d'appel). Sans rôle, la quarantaine utilise une exclusion temporaire.">
                <RoleSelect value={s.quarantine_role} onChange={(v) => set((d) => ({ ...d, quarantine_role: v }))} />
              </Field>
              <Field label="Rôle mentionné lors des alertes"><RoleSelect value={s.alert_role} onChange={(v) => set((d) => ({ ...d, alert_role: v }))} /></Field>
              <p className="text-xs text-slate-500">Les alertes sont envoyées dans le salon de journaux « Sécurité » (page Journaux).</p>
            </div>
          </Card>
        </Grid>
      )}

      {tab === 'honeypot' && (
        <div className="space-y-4">
          <HoneypotActions strict={h.score_threshold <= 1 && h.action === 'kick' && h.delete_message} dirty={hp.dirty} hasChannels={(hp.draft?.channels.length ?? 0) > 0} onStrict={() => hp.update((d) => ({ ...d, enabled: true, score_threshold: 1, action: 'kick', delete_message: true, watch_reactions: false }))} />
          <Grid>
            <Card title="Salons pièges" icon={<Bug className="h-4 w-4" />} description="Salons visibles mais qu'aucun membre légitime ne devrait utiliser (ex. #ne-pas-écrire).">
              <div className="space-y-3">
                <Toggle checked={h.enabled} onChange={(v) => hp.update((d) => ({ ...d, enabled: v }))} label="Activer le honeypot" />
                <Field label="Salons pièges"><ChannelMultiSelect value={h.channels} onChange={(v) => hp.update((d) => ({ ...d, channels: v }))} /></Field>
                <Toggle checked={h.delete_message} onChange={(v) => hp.update((d) => ({ ...d, delete_message: v }))} label="Supprimer les messages postés" />
                <Toggle checked={h.watch_reactions} onChange={(v) => hp.update((d) => ({ ...d, watch_reactions: v }))} label="Surveiller aussi les réactions" />
              </div>
            </Card>
            <Card title="Sanctions & faux positifs" description="Score 1 = sanction au premier message. Au-delà, la sanction exige un score cumulé (24 h) nourri par des signaux forts : liens, mentions, compte récent, arrivée récente, récidive. Les administrateurs et la liste blanche ne sont jamais sanctionnés.">
              <div className="space-y-3">
                <Field label="Score requis pour sanctionner"><NumberInput value={h.score_threshold} min={1} max={20} onChange={(v) => hp.update((d) => ({ ...d, score_threshold: v }))} /></Field>
                <Field label="Sanction"><ActionSelect value={h.action} onChange={(v) => hp.update((d) => ({ ...d, action: v }))} /></Field>
                <Field label="Membres autorisés"><UserListEditor value={h.exempt_users} onChange={(v) => hp.update((d) => ({ ...d, exempt_users: v }))} /></Field>
                <Field label="Rôles autorisés"><RoleMultiSelect value={h.exempt_roles} onChange={(v) => hp.update((d) => ({ ...d, exempt_roles: v }))} /></Field>
              </div>
            </Card>
          </Grid>
          <Card title="Historique du honeypot">
            <HoneypotHits />
          </Card>
        </div>
      )}

      {tab === 'quarantine' && (
        <Card title="Membres en quarantaine" description="Mis en quarantaine par le honeypot, l'anti-nuke ou manuellement (/quarantine).">
          <Quarantines />
        </Card>
      )}

      <SaveBar
        dirty={sec.dirty || hp.dirty}
        saving={sec.saving || hp.saving}
        onSave={() => {
          if (sec.dirty) sec.save()
          if (hp.dirty) hp.save()
        }}
        onReset={() => {
          sec.reset()
          hp.reset()
        }}
      />
    </div>
  )
}
