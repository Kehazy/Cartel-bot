import { Settings, Download, Upload, RotateCcw, Info, ExternalLink, Copy, ShieldCheck, Gavel, ScrollText, DoorOpen } from 'lucide-react'
import { useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import { useGuild } from '../context/GuildContext'
import { Button, Card, Confirm, Field, Grid, Input, PageHeader } from '../components/ui'
import { api, errorMessage } from '../lib/api'
import { toast, useAction, useApi } from '../lib/hooks'
import type { GuildConfig, GuildSummary } from '../lib/types'

export default function SettingsPage() {
  const { guildId, config, meta, replaceConfig } = useGuild()
  const { data: guilds } = useApi<GuildSummary[]>('/guilds')
  const guild = guilds?.find((g) => g.id === guildId)
  const fileRef = useRef<HTMLInputElement>(null)
  const [pending, setPending] = useState<GuildConfig | null>(null)
  const [resetOpen, setResetOpen] = useState(false)
  const { busy, run } = useAction()

  const exportConfig = () => {
    if (!config) return
    const blob = new Blob([JSON.stringify(config, null, 2)], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `nexus-config-${guildId}.json`
    a.click()
    URL.revokeObjectURL(url)
  }

  const onFile = async (f: File | undefined) => {
    if (!f) return
    if (f.size > 512 * 1024) return toast('Fichier trop volumineux (512 Ko max)', 'error')
    try {
      const parsed = JSON.parse(await f.text())
      if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) throw new Error('Format invalide')
      setPending(parsed as GuildConfig)
    } catch (e) {
      toast(`Fichier illisible : ${errorMessage(e)}`, 'error')
    } finally {
      if (fileRef.current) fileRef.current.value = ''
    }
  }

  const copy = (v: string) => navigator.clipboard.writeText(v).then(() => toast('Copié'), () => toast('Copie impossible', 'error'))

  return (
    <div className="space-y-6">
      <PageHeader title="Paramètres" description="Informations, sauvegarde et restauration de la configuration" icon={<Settings className="h-6 w-6" />} />
      <Grid>
        <Card title="Informations" icon={<Info className="h-4 w-4" />}>
          <div className="space-y-3">
            <Field label="ID du serveur">
              <div className="flex gap-2"><Input readOnly value={guildId} /><Button variant="secondary" onClick={() => copy(guildId)} aria-label="Copier"><Copy className="h-4 w-4" /></Button></div>
            </Field>
            <Field label="ID du bot">
              <div className="flex gap-2"><Input readOnly value={meta?.bot_id ?? ''} /><Button variant="secondary" onClick={() => meta && copy(meta.bot_id)} aria-label="Copier"><Copy className="h-4 w-4" /></Button></div>
            </Field>
            <p className="text-sm text-slate-400">
              {meta ? `${meta.channels.length} salons, ${meta.roles.length} rôles. Le rôle le plus haut du bot est en position ${meta.bot_top_role_position} : il ne peut gérer que les rôles et membres situés en dessous.` : ''}
            </p>
            {guild && (
              <a href={guild.invite_url} target="_blank" rel="noreferrer" className="inline-flex items-center gap-2 text-sm text-violet-300 hover:text-violet-200">
                <ExternalLink className="h-4 w-4" /> Lien d’invitation (pour mettre à jour les permissions du bot)
              </a>
            )}
          </div>
        </Card>
        <Card title="Sauvegarde" description="Exportez la configuration complète au format JSON ou restaurez une sauvegarde.">
          <div className="space-y-3">
            <Button variant="secondary" className="w-full" icon={<Download className="h-4 w-4" />} onClick={exportConfig} disabled={!config}>Exporter la configuration</Button>
            <Button variant="secondary" className="w-full" icon={<Upload className="h-4 w-4" />} onClick={() => fileRef.current?.click()}>Importer une configuration</Button>
            <input ref={fileRef} type="file" accept="application/json,.json" className="hidden" onChange={(e) => onFile(e.target.files?.[0])} />
            <p className="text-xs text-slate-500">L’import est validé par le serveur. Les salons et rôles d’un autre serveur seront ignorés par le bot s’ils n’existent pas ici.</p>
            <div className="border-t border-white/5 pt-3">
              <Button variant="danger" className="w-full" icon={<RotateCcw className="h-4 w-4" />} onClick={() => setResetOpen(true)}>Réinitialiser toute la configuration</Button>
            </div>
          </div>
        </Card>
      </Grid>
      <Card title="Raccourcis">
        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
          {[
            { to: 'security', label: 'Sécurité & anti-raid', icon: ShieldCheck },
            { to: 'moderation', label: 'Modération', icon: Gavel },
            { to: 'logs', label: 'Salons de logs', icon: ScrollText },
            { to: 'welcome', label: 'Bienvenue & autorôles', icon: DoorOpen },
          ].map((l) => (
            <Link key={l.to} to={`/guild/${guildId}/${l.to}`} className="flex items-center gap-2 rounded-xl bg-ink-800/60 px-3 py-3 text-sm text-slate-200 transition hover:bg-ink-700">
              <l.icon className="h-4 w-4 text-violet-300" /> {l.label}
            </Link>
          ))}
        </div>
      </Card>
      <Confirm
        open={!!pending}
        onClose={() => setPending(null)}
        busy={busy}
        title="Remplacer la configuration ?"
        message="La configuration actuelle sera entièrement remplacée par le fichier importé. Pensez à exporter l’actuelle avant."
        confirmLabel="Importer"
        onConfirm={async () => {
          const cfg = await run(() => api.put<GuildConfig>(`/guilds/${guildId}/config`, pending), 'Configuration importée')
          if (cfg) replaceConfig(cfg)
          setPending(null)
        }}
      />
      <Confirm
        open={resetOpen}
        onClose={() => setResetOpen(false)}
        busy={busy}
        title="Réinitialiser la configuration ?"
        message="Tous les modules reviendront à leurs valeurs par défaut (désactivés). L’historique, les sanctions et les niveaux sont conservés."
        confirmLabel="Réinitialiser"
        onConfirm={async () => {
          const cfg = await run(() => api.post<GuildConfig>(`/guilds/${guildId}/config/reset`), 'Configuration réinitialisée')
          if (cfg) replaceConfig(cfg)
          setResetOpen(false)
        }}
      />
    </div>
  )
}
