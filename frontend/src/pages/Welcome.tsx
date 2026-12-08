import { DoorOpen, DoorClosed, Hash, ImageIcon, Mail, Send, UserPlus, RefreshCw, ShieldCheck, Wand2, Eye } from 'lucide-react'
import { useMemo, useState } from 'react'
import { useGuild, useSection } from '../context/GuildContext'
import { EmbedEditor, Variables } from '../components/EmbedEditor'
import { ChannelSelect, RoleMultiSelect, RoleSelect } from '../components/pickers'
import { Button, Card, ColorInput, Confirm, Field, Input, Modal, NumberInput, PageHeader, SaveBar, Tabs, Textarea, Toggle } from '../components/ui'
import { api } from '../lib/api'
import { useAction } from '../lib/hooks'
import type { GuildConfig, SetupResult } from '../lib/types'

type Tab = 'verification' | 'welcome' | 'image' | 'goodbye' | 'counter'

function ImagePreview() {
  const { guildId, config } = useGuild()
  const [nonce, setNonce] = useState(0)
  const [failed, setFailed] = useState(false)
  // L'aperçu est généré par le serveur à partir de la configuration enregistrée.
  const key = useMemo(() => `${JSON.stringify(config?.welcome.image ?? {}).length}-${nonce}-${Date.now()}`, [config?.welcome.image, nonce])
  return (
    <div className="space-y-2">
      <div className="overflow-hidden rounded-xl border border-white/5 bg-ink-900">
        {failed ? (
          <p className="p-8 text-center text-sm text-slate-500">Aperçu indisponible (le bot doit être connecté).</p>
        ) : (
          <img key={key} src={`/api/guilds/${guildId}/welcome/preview.png?v=${encodeURIComponent(key)}`} alt="Aperçu de l'image de bienvenue" className="w-full" onError={() => setFailed(true)} onLoad={() => setFailed(false)} />
        )}
      </div>
      <Button variant="ghost" icon={<RefreshCw className="h-4 w-4" />} onClick={() => { setFailed(false); setNonce((n) => n + 1) }}>
        Régénérer l’aperçu
      </Button>
    </div>
  )
}

function Verification({ v }: { v: ReturnType<typeof useSection<'verification'>> }) {
  const { guildId, replaceConfig, config } = useGuild()
  const { busy, run } = useAction()
  const [setupOpen, setSetupOpen] = useState(false)
  const [restrict, setRestrict] = useState(false)
  const [steps, setSteps] = useState<string[] | null>(null)
  const [unrestrict, setUnrestrict] = useState(false)
  if (!v.draft) return null
  const d = v.draft
  const saved = config?.verification
  return (
    <>
      <Card title="Processus d'accueil" icon={<ShieldCheck className="h-4 w-4" />} description="Les nouveaux membres cliquent sur « J'accepte le règlement » pour recevoir le rôle vérifié. Avec la restriction, les comptes non vérifiés (et la plupart des bots de raid) ne voient aucun salon.">
        <div className="space-y-4">
          <div className="flex flex-wrap items-center gap-3 rounded-xl border border-violet-500/20 bg-violet-500/5 p-3">
            <Wand2 className="h-5 w-5 text-violet-300" />
            <p className="min-w-0 flex-1 text-sm text-slate-300">Configuration automatique : crée le rôle « ✅ Vérifié » et le salon « ✅・vérification » si besoin, puis publie le panneau.</p>
            <Button busy={busy} disabled={v.dirty} title={v.dirty ? 'Enregistrez d’abord vos modifications' : undefined} onClick={() => setSetupOpen(true)}>Configurer automatiquement</Button>
          </div>
          <Toggle checked={d.enabled} onChange={(x) => v.update((c) => ({ ...c, enabled: x }))} label="Activer la vérification" />
          <div className="grid gap-4 md:grid-cols-3">
            <Field label="Salon de vérification"><ChannelSelect value={d.channel} onChange={(x) => v.update((c) => ({ ...c, channel: x }))} /></Field>
            <Field label="Rôle attribué"><RoleSelect value={d.role} onChange={(x) => v.update((c) => ({ ...c, role: x }))} /></Field>
            <Field label="Âge minimum du compte" hint="0 = aucun"><NumberInput value={d.min_account_age_days} onChange={(x) => v.update((c) => ({ ...c, min_account_age_days: x }))} min={0} max={3650} suffix="jours" /></Field>
          </div>
          <div className="grid gap-4 md:grid-cols-[1fr_12rem]">
            <Field label="Titre"><Input value={d.title} maxLength={256} onChange={(e) => v.update((c) => ({ ...c, title: e.target.value }))} /></Field>
            <Field label="Couleur"><ColorInput value={d.color} onChange={(x) => v.update((c) => ({ ...c, color: x }))} /></Field>
          </div>
          <Field label="Message" hint="Variables : {server}, {member_count}"><Textarea value={d.description.split('\\n').join('\n')} rows={4} maxLength={4000} onChange={(e) => v.update((c) => ({ ...c, description: e.target.value }))} /></Field>
          <Field label="Texte du bouton"><Input value={d.button_label} maxLength={80} onChange={(e) => v.update((c) => ({ ...c, button_label: e.target.value }))} /></Field>
          <div className="flex flex-wrap gap-2 border-t border-white/5 pt-4">
            <Button variant="secondary" busy={busy} disabled={v.dirty || !saved?.channel || !saved?.role} icon={<Send className="h-4 w-4" />} onClick={() => run(() => api.post(`/guilds/${guildId}/verification/panel`), 'Panneau publié')}>Publier le panneau</Button>
            {saved?.restrict_unverified && <Button variant="secondary" icon={<Eye className="h-4 w-4" />} onClick={() => setUnrestrict(true)}>Rendre les salons visibles à tous</Button>}
          </div>
          {saved?.restrict_unverified && <p className="text-xs text-emerald-300">Restriction active : seuls les membres vérifiés voient les salons.</p>}
        </div>
      </Card>
      <Modal
        open={setupOpen}
        onClose={() => setSetupOpen(false)}
        title="Configurer la vérification"
        footer={
          <>
            <Button variant="ghost" onClick={() => setSetupOpen(false)}>Annuler</Button>
            <Button
              busy={busy}
              onClick={async () => {
                const r = await run(() => api.post<SetupResult>(`/guilds/${guildId}/verification/setup`, { restrict }), 'Vérification configurée')
                if (r) {
                  replaceConfig(r.config)
                  setSteps(r.steps)
                  setSetupOpen(false)
                }
              }}
            >
              Lancer
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <p className="text-sm text-slate-300">Le bot va créer le rôle et le salon manquants, activer la vérification et publier le panneau.</p>
          <Toggle checked={restrict} onChange={setRestrict} label="Masquer les salons aux membres non vérifiés" description="Retire « Voir les salons » à @everyone et l'accorde au rôle vérifié. Les salons où @everyone a une autorisation explicite restent visibles. Réversible à tout moment." />
          {restrict && <p className="rounded-xl bg-amber-500/10 p-3 text-xs text-amber-200">Les membres actuels sans le rôle vérifié perdront aussi l'accès jusqu'à ce qu'ils cliquent sur le bouton.</p>}
        </div>
      </Modal>
      <Modal open={!!steps} onClose={() => setSteps(null)} title="Vérification prête ✅">
        <ul className="list-inside list-disc space-y-1 text-sm text-slate-300">{steps?.map((s) => <li key={s}>{s.replace(/<#(\d+)>/g, '#$1')}</li>)}</ul>
      </Modal>
      <Confirm
        open={unrestrict}
        onClose={() => setUnrestrict(false)}
        busy={busy}
        danger={false}
        title="Rendre les salons visibles ?"
        message="@everyone retrouve la permission « Voir les salons ». La vérification reste disponible."
        confirmLabel="Confirmer"
        onConfirm={async () => {
          const r = await run(() => api.post<{ config: GuildConfig }>(`/guilds/${guildId}/verification/unrestrict`), 'Salons visibles par tous')
          if (r) replaceConfig(r.config)
          setUnrestrict(false)
        }}
      />
    </>
  )
}

export default function WelcomePage() {
  const { guildId } = useGuild()
  const [tab, setTab] = useState<Tab>('verification')
  const w = useSection('welcome')
  const g = useSection('goodbye')
  const c = useSection('counter')
  const v = useSection('verification')
  const { busy, run } = useAction()
  if (!w.draft || !g.draft || !c.draft) return null
  const wd = w.draft
  const dirty = w.dirty || g.dirty || c.dirty || v.dirty

  return (
    <div className="space-y-6">
      <PageHeader
        title="Bienvenue & départs"
        description="Messages d'accueil, image personnalisée, rôles automatiques et compteur"
        icon={<DoorOpen className="h-6 w-6" />}
        actions={
          <Button variant="secondary" busy={busy} disabled={w.dirty || !wd.channel} title={w.dirty ? 'Enregistrez avant de tester' : undefined} icon={<Send className="h-4 w-4" />} onClick={() => run(() => api.post(`/guilds/${guildId}/welcome/test`), 'Message de bienvenue de test envoyé')}>
            Tester la bienvenue
          </Button>
        }
      />
      <Tabs<Tab>
        value={tab}
        onChange={setTab}
        tabs={[
          { id: 'verification', label: 'Vérification', icon: <ShieldCheck className="h-4 w-4" /> },
          { id: 'welcome', label: 'Bienvenue', icon: <DoorOpen className="h-4 w-4" /> },
          { id: 'image', label: 'Image', icon: <ImageIcon className="h-4 w-4" /> },
          { id: 'goodbye', label: 'Départs', icon: <DoorClosed className="h-4 w-4" /> },
          { id: 'counter', label: 'Compteur', icon: <Hash className="h-4 w-4" /> },
        ]}
      />

      {tab === 'verification' && <Verification v={v} />}

      {tab === 'welcome' && (
        <>
          <Card title="Message de bienvenue">
            <div className="space-y-4">
              <Toggle checked={wd.enabled} onChange={(v) => w.update((d) => ({ ...d, enabled: v }))} label="Activer le message de bienvenue" />
              <Field label="Salon"><ChannelSelect value={wd.channel} onChange={(v) => w.update((d) => ({ ...d, channel: v }))} /></Field>
              <Field label="Message (hors embed)"><Textarea value={wd.message} rows={2} maxLength={2000} onChange={(e) => w.update((d) => ({ ...d, message: e.target.value }))} /></Field>
              <Variables />
            </div>
          </Card>
          <Card title="Embed"><EmbedEditor value={wd.embed} onChange={(v) => w.update((d) => ({ ...d, embed: v }))} /></Card>
          <div className="grid gap-4 lg:grid-cols-2">
            <Card title="Message privé" icon={<Mail className="h-4 w-4" />}>
              <div className="space-y-3">
                <Toggle checked={wd.dm_enabled} onChange={(v) => w.update((d) => ({ ...d, dm_enabled: v }))} label="Envoyer un MP au nouveau membre" description="Ignoré silencieusement si le membre bloque les MP" />
                <Textarea value={wd.dm_message} rows={4} maxLength={2000} disabled={!wd.dm_enabled} onChange={(e) => w.update((d) => ({ ...d, dm_message: e.target.value }))} />
              </div>
            </Card>
            <Card title="Rôles automatiques" icon={<UserPlus className="h-4 w-4" />} description="Attribués à l'arrivée (sauf si l'anti-raid met le membre en quarantaine).">
              <div className="space-y-4">
                <Field label="Membres"><RoleMultiSelect value={wd.autoroles} onChange={(v) => w.update((d) => ({ ...d, autoroles: v }))} max={10} /></Field>
                <Field label="Bots autorisés"><RoleMultiSelect value={wd.bot_autoroles} onChange={(v) => w.update((d) => ({ ...d, bot_autoroles: v }))} max={10} /></Field>
              </div>
            </Card>
          </div>
        </>
      )}

      {tab === 'image' && (
        <Card title="Image de bienvenue" description="Carte générée avec l'avatar du membre, jointe au message de bienvenue.">
          <div className="grid gap-6 lg:grid-cols-2">
            <div className="space-y-4">
              <Toggle checked={wd.image.enabled} onChange={(v) => w.update((d) => ({ ...d, image: { ...d.image, enabled: v } }))} label="Joindre une image" />
              <Field label="Titre"><Input value={wd.image.title} maxLength={100} onChange={(e) => w.update((d) => ({ ...d, image: { ...d.image, title: e.target.value } }))} /></Field>
              <Field label="Sous-titre"><Input value={wd.image.subtitle} maxLength={100} onChange={(e) => w.update((d) => ({ ...d, image: { ...d.image, subtitle: e.target.value } }))} /></Field>
              <div className="grid grid-cols-2 gap-3">
                <Field label="Fond"><ColorInput value={wd.image.background_color} onChange={(v) => w.update((d) => ({ ...d, image: { ...d.image, background_color: v } }))} /></Field>
                <Field label="Accent"><ColorInput value={wd.image.accent_color} onChange={(v) => w.update((d) => ({ ...d, image: { ...d.image, accent_color: v } }))} /></Field>
              </div>
              <Field label="Image de fond (URL https://, optionnelle)" hint="PNG, JPEG ou WebP, 8 Mo max — remplace la couleur de fond">
                <Input value={wd.image.background_url} placeholder="https://…" onChange={(e) => w.update((d) => ({ ...d, image: { ...d.image, background_url: e.target.value.trim() } }))} />
              </Field>
              <Variables />
            </div>
            <div>
              <p className="mb-2 text-sm text-slate-400">Aperçu {w.dirty && <span className="text-amber-300">(enregistrez pour voir vos modifications)</span>}</p>
              <ImagePreview />
            </div>
          </div>
        </Card>
      )}

      {tab === 'goodbye' && (
        <>
          <Card title="Message de départ">
            <div className="space-y-4">
              <Toggle checked={g.draft.enabled} onChange={(v) => g.update((d) => ({ ...d, enabled: v }))} label="Activer le message de départ" />
              <Field label="Salon"><ChannelSelect value={g.draft.channel} onChange={(v) => g.update((d) => ({ ...d, channel: v }))} /></Field>
              <Field label="Message (hors embed)"><Textarea value={g.draft.message} rows={2} maxLength={2000} onChange={(e) => g.update((d) => ({ ...d, message: e.target.value }))} /></Field>
              <Variables />
            </div>
          </Card>
          <Card title="Embed"><EmbedEditor value={g.draft.embed} onChange={(v) => g.update((d) => ({ ...d, embed: v }))} /></Card>
        </>
      )}

      {tab === 'counter' && (
        <Card title="Compteur de membres" description="Renomme un salon (vocal de préférence) avec le nombre de membres. Discord limite les renommages : mise à jour toutes les 6 minutes au plus.">
          <div className="space-y-4">
            <Toggle checked={c.draft.enabled} onChange={(v) => c.update((d) => ({ ...d, enabled: v }))} label="Activer le compteur" />
            <div className="grid gap-4 md:grid-cols-2">
              <Field label="Salon"><ChannelSelect value={c.draft.channel} kinds={['voice', 'text', 'news', 'stage']} onChange={(v) => c.update((d) => ({ ...d, channel: v }))} /></Field>
              <Field label="Format" hint="{count} = nombre de membres"><Input value={c.draft.format} maxLength={90} onChange={(e) => c.update((d) => ({ ...d, format: e.target.value }))} /></Field>
            </div>
          </div>
        </Card>
      )}

      <SaveBar
        dirty={dirty}
        saving={w.saving || g.saving || c.saving || v.saving}
        onSave={() => {
          if (w.dirty) w.save()
          if (g.dirty) g.save()
          if (c.dirty) c.save()
          if (v.dirty) v.save()
        }}
        onReset={() => {
          w.reset()
          g.reset()
          c.reset()
          v.reset()
        }}
      />
    </div>
  )
}
