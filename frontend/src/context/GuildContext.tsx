import { createContext, type ReactNode, useCallback, useContext, useEffect, useMemo, useState } from 'react'
import { api, errorMessage } from '../lib/api'
import { toast } from '../lib/hooks'
import type { GuildConfig, GuildMeta, Section } from '../lib/types'

interface GuildCtx {
  guildId: string
  meta: GuildMeta | null
  config: GuildConfig | null
  error: string | null
  reload: () => Promise<void>
  saveSection: <S extends Section>(section: S, value: GuildConfig[S]) => Promise<boolean>
  replaceConfig: (cfg: GuildConfig) => void
}

const Ctx = createContext<GuildCtx | null>(null)

export function GuildProvider({ guildId, children }: { guildId: string; children: ReactNode }) {
  const [meta, setMeta] = useState<GuildMeta | null>(null)
  const [config, setConfig] = useState<GuildConfig | null>(null)
  const [error, setError] = useState<string | null>(null)

  const reload = useCallback(async () => {
    setError(null)
    try {
      const [m, c] = await Promise.all([api.get<GuildMeta>(`/guilds/${guildId}/meta`), api.get<GuildConfig>(`/guilds/${guildId}/config`)])
      setMeta(m)
      setConfig(c)
    } catch (e) {
      setError(errorMessage(e))
    }
  }, [guildId])

  useEffect(() => {
    setMeta(null)
    setConfig(null)
    reload()
  }, [reload])

  const saveSection = useCallback(
    async <S extends Section>(section: S, value: GuildConfig[S]) => {
      try {
        const cfg = await api.put<GuildConfig>(`/guilds/${guildId}/config/${section}`, value)
        // Ne fusionne que la section enregistrée : plusieurs sauvegardes simultanées ne s'écrasent pas.
        setConfig((c) => (c ? { ...c, [section]: cfg[section] } : cfg))
        toast('Configuration enregistrée')
        return true
      } catch (e) {
        toast(errorMessage(e), 'error')
        return false
      }
    },
    [guildId],
  )

  const value = useMemo(() => ({ guildId, meta, config, error, reload, saveSection, replaceConfig: setConfig }), [guildId, meta, config, error, reload, saveSection])
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>
}

export function useGuild() {
  const c = useContext(Ctx)
  if (!c) throw new Error('useGuild hors GuildProvider')
  return c
}

/** Brouillon modifiable d'une section de configuration, avec détection des changements. */
export function useSection<S extends Section>(section: S) {
  const { config, saveSection } = useGuild()
  const saved = config?.[section] ?? null
  const [draft, setDraft] = useState<GuildConfig[S] | null>(saved)
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    setDraft(saved)
  }, [saved])

  const dirty = useMemo(() => JSON.stringify(draft) !== JSON.stringify(saved), [draft, saved])

  const update = useCallback((fn: (d: GuildConfig[S]) => GuildConfig[S]) => setDraft((d) => (d ? fn(structuredClone(d)) : d)), [])

  const save = useCallback(async () => {
    if (!draft) return
    setSaving(true)
    await saveSection(section, draft)
    setSaving(false)
  }, [draft, saveSection, section])

  const reset = useCallback(() => setDraft(saved), [saved])

  return { draft, setDraft, update, dirty, saving, save, reset }
}
