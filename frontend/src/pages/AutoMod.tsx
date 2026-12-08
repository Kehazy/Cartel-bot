import { Bot, Ban, Link2, CaseUpper, Smile, ShieldOff, Zap } from 'lucide-react'
import { useSection } from '../context/GuildContext'
import { ChannelMultiSelect, RoleMultiSelect } from '../components/pickers'
import { Card, Field, Grid, NumberInput, PageHeader, SaveBar, Select, TagInput, Toggle } from '../components/ui'

export default function AutoModPage() {
  const { draft, update, dirty, saving, save, reset } = useSection('automod')
  if (!draft) return null
  const set = <K extends keyof typeof draft>(k: K, v: (typeof draft)[K]) => update((d) => ({ ...d, [k]: v }))
  return (
    <div className="space-y-6">
      <PageHeader title="AutoMod" description="Filtrage automatique des messages (mots interdits, liens, majuscules, emojis)" icon={<Bot className="h-6 w-6" />} />

      <Card>
        <Toggle checked={draft.enabled} onChange={(v) => set('enabled', v)} label="Activer l'AutoMod" description="Les membres ayant « Gérer les messages », la liste blanche et les rôles exemptés ne sont jamais filtrés. L’anti-spam et l’anti-phishing se règlent dans Sécurité." />
      </Card>

      <Grid>
        <Card title="Mots interdits" icon={<Ban className="h-4 w-4" />} description="Détection insensible à la casse et aux accents, sur des mots entiers.">
          <TagInput value={draft.banned_words} onChange={(v) => set('banned_words', v)} placeholder="Ajouter un mot puis Entrée" max={500} />
        </Card>
        <Card title="Liens & invitations" icon={<Link2 className="h-4 w-4" />}>
          <div className="space-y-3">
            <Toggle checked={draft.block_invites} onChange={(v) => set('block_invites', v)} label="Bloquer les invitations Discord" description="Les invitations vers ce serveur restent autorisées" />
            <Toggle checked={draft.block_links} onChange={(v) => set('block_links', v)} label="Bloquer tous les liens" />
            <Field label="Domaines autorisés" hint="Toujours acceptés, sous-domaines inclus (ex. youtube.com)">
              <TagInput value={draft.allowed_domains} onChange={(v) => set('allowed_domains', v.map((x) => x.toLowerCase().replace(/^https?:\/\//, '').replace(/\/.*$/, '')))} placeholder="exemple.com" max={200} />
            </Field>
          </div>
        </Card>
        <Card title="Majuscules" icon={<CaseUpper className="h-4 w-4" />}>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Pourcentage maximal" hint="0 = désactivé"><NumberInput value={draft.max_caps_percent} onChange={(v) => set('max_caps_percent', v)} min={0} max={100} suffix="%" /></Field>
            <Field label="À partir de" hint="Lettres minimum pour vérifier"><NumberInput value={draft.caps_min_length} onChange={(v) => set('caps_min_length', v)} min={1} max={2000} suffix="lettres" /></Field>
          </div>
        </Card>
        <Card title="Emojis" icon={<Smile className="h-4 w-4" />}>
          <Field label="Emojis maximum par message" hint="0 = désactivé"><NumberInput value={draft.max_emojis} onChange={(v) => set('max_emojis', v)} min={0} max={100} /></Field>
        </Card>
        <Card title="Sanction" icon={<Zap className="h-4 w-4" />} description="Le message fautif est toujours supprimé.">
          <div className="grid grid-cols-2 gap-3">
            <Field label="Action">
              <Select value={draft.action} onChange={(v) => set('action', v as typeof draft.action)} options={[{ value: 'delete', label: 'Supprimer seulement' }, { value: 'warn', label: 'Supprimer + avertir' }, { value: 'timeout', label: 'Supprimer + timeout' }]} />
            </Field>
            {draft.action === 'timeout' && <Field label="Durée"><NumberInput value={draft.timeout_minutes} onChange={(v) => set('timeout_minutes', v)} min={1} max={40320} suffix="min" /></Field>}
          </div>
          {draft.action === 'warn' && <p className="mt-2 text-xs text-slate-500">Les avertissements comptent pour les sanctions progressives (Modération → Paramètres).</p>}
        </Card>
        <Card title="Exemptions" icon={<ShieldOff className="h-4 w-4" />}>
          <div className="space-y-4">
            <Field label="Rôles exemptés"><RoleMultiSelect value={draft.exempt_roles} onChange={(v) => set('exempt_roles', v)} /></Field>
            <Field label="Salons exemptés"><ChannelMultiSelect value={draft.exempt_channels} onChange={(v) => set('exempt_channels', v)} /></Field>
          </div>
        </Card>
      </Grid>
      <SaveBar dirty={dirty} saving={saving} onSave={save} onReset={reset} />
    </div>
  )
}
