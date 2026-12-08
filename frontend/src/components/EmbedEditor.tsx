import type { EmbedConfig } from '../lib/types'
import { ColorInput, Field, Input, Textarea, Toggle } from './ui'

export const VARIABLES = ['{user}', '{user.name}', '{user.id}', '{user.tag}', '{server}', '{member_count}', '{boost_count}', '{boost_level}']

const SAMPLE: Record<string, string> = {
  '{user}': '@Neo',
  '{user.name}': 'Neo',
  '{user.id}': '123456789012345678',
  '{user.tag}': 'neo',
  '{server}': 'Mon Serveur',
  '{member_count}': '1 337',
  '{count}': '1 337',
  '{boost_count}': '14',
  '{boost_level}': '2',
  '{level}': '5',
}

export function preview(text: string) {
  return Object.entries(SAMPLE).reduce((t, [k, v]) => t.split(k).join(v), text)
}

export function Variables({ extra = [] }: { extra?: string[] }) {
  return (
    <p className="text-xs text-slate-500">
      Variables :{' '}
      {[...VARIABLES, ...extra].map((v) => (
        <code key={v} className="mr-1 rounded bg-ink-700 px-1 py-0.5 text-violet-300">
          {v}
        </code>
      ))}
    </p>
  )
}

export function EmbedEditor({ value, onChange }: { value: EmbedConfig; onChange: (v: EmbedConfig) => void }) {
  const set = <K extends keyof EmbedConfig>(k: K, v: EmbedConfig[K]) => onChange({ ...value, [k]: v })
  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <div className="space-y-3">
        <Toggle checked={value.enabled} onChange={(v) => set('enabled', v)} label="Utiliser un embed" />
        <Field label="Titre">
          <Input value={value.title} maxLength={256} onChange={(e) => set('title', e.target.value)} disabled={!value.enabled} />
        </Field>
        <Field label="Description">
          <Textarea value={value.description} rows={4} maxLength={4000} onChange={(e) => set('description', e.target.value)} disabled={!value.enabled} />
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Couleur">
            <ColorInput value={value.color} onChange={(v) => set('color', v)} />
          </Field>
          <Field label="Pied de page">
            <Input value={value.footer} maxLength={2048} onChange={(e) => set('footer', e.target.value)} disabled={!value.enabled} />
          </Field>
        </div>
        <Field label="Image (URL https://)">
          <Input value={value.image_url} placeholder="https://…" onChange={(e) => set('image_url', e.target.value.trim())} disabled={!value.enabled} />
        </Field>
        <Toggle checked={value.thumbnail_avatar} onChange={(v) => set('thumbnail_avatar', v)} label="Avatar du membre en miniature" disabled={!value.enabled} />
      </div>
      <EmbedPreview embed={value} />
    </div>
  )
}

export function EmbedPreview({ embed, content }: { embed: EmbedConfig; content?: string }) {
  return (
    <div className="rounded-xl bg-[#313338] p-4 font-[system-ui] text-[15px] text-[#dbdee1]">
      <div className="flex gap-3">
        <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-violet-500 to-blue-500 text-sm font-bold text-white">C</div>
        <div className="min-w-0 flex-1">
          <p className="text-sm">
            <span className="font-medium text-white">Le Cartel</span> <span className="ml-1 rounded bg-[#5865f2] px-1 text-[10px] font-semibold text-white">APP</span>
          </p>
          {content && <p className="whitespace-pre-wrap">{preview(content)}</p>}
          {embed.enabled && (
            <div className="mt-1 max-w-md overflow-hidden rounded border-l-4 bg-[#2b2d31] p-3" style={{ borderColor: embed.color }}>
              <div className="flex gap-3">
                <div className="min-w-0 flex-1">
                  {embed.title && <p className="font-semibold text-white">{preview(embed.title)}</p>}
                  {embed.description && <p className="mt-1 whitespace-pre-wrap text-sm">{preview(embed.description).replace(/\*\*(.+?)\*\*/g, '$1')}</p>}
                </div>
                {embed.thumbnail_avatar && <div className="h-16 w-16 shrink-0 rounded bg-gradient-to-br from-violet-400/60 to-blue-400/60" />}
              </div>
              {embed.image_url && <img src={embed.image_url} alt="" className="mt-2 max-h-40 rounded" onError={(e) => (e.currentTarget.style.display = 'none')} />}
              {embed.footer && <p className="mt-2 text-xs text-[#b5bac1]">{preview(embed.footer)}</p>}
            </div>
          )}
        </div>
      </div>
    </div>
  )
}
