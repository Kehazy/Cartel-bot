import { useCallback, useEffect, useRef, useState } from 'react'
import { api, errorMessage } from './api'
import type { LiveEvent, UserInfo } from './types'

/** Chargement d'une ressource GET avec rechargement manuel. */
export function useApi<T>(path: string | null, deps: unknown[] = []) {
  const [data, setData] = useState<T | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const seq = useRef(0)

  const load = useCallback(async () => {
    if (!path) return
    const id = ++seq.current
    setLoading(true)
    try {
      const d = await api.get<T>(path)
      if (id === seq.current) {
        setData(d)
        setError(null)
      }
    } catch (e) {
      if (id === seq.current) setError(errorMessage(e))
    } finally {
      if (id === seq.current) setLoading(false)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, ...deps])

  useEffect(() => {
    load()
  }, [load])

  return { data, setData, error, loading, reload: load }
}

// ---------------------------------------------------------------- résolution des utilisateurs

const userCache = new Map<string, UserInfo | null>()
const pending = new Map<string, Set<string>>()
const listeners = new Set<() => void>()
let timer: ReturnType<typeof setTimeout> | null = null

function flush(guildId: string) {
  const ids = [...(pending.get(guildId) ?? [])].filter((i) => !userCache.has(i))
  pending.delete(guildId)
  if (!ids.length) return
  for (let i = 0; i < ids.length; i += 100) {
    const chunk = ids.slice(i, i + 100)
    api
      .post<Record<string, UserInfo>>(`/guilds/${guildId}/users`, { ids: chunk })
      .then((res) => {
        for (const id of chunk) userCache.set(id, res[id] ?? null)
        listeners.forEach((l) => l())
      })
      .catch(() => {
        for (const id of chunk) userCache.set(id, null)
      })
  }
}

/** Résout un lot d'identifiants en profils (regroupés en une seule requête). */
export function useUsers(guildId: string | undefined, ids: (string | null | undefined)[]) {
  const [, force] = useState(0)
  const key = ids.filter(Boolean).join(',')
  useEffect(() => {
    const l = () => force((n) => n + 1)
    listeners.add(l)
    return () => {
      listeners.delete(l)
    }
  }, [])
  useEffect(() => {
    if (!guildId) return
    const missing = ids.filter((i): i is string => !!i && !userCache.has(i))
    if (!missing.length) return
    const set = pending.get(guildId) ?? new Set<string>()
    missing.forEach((m) => set.add(m))
    pending.set(guildId, set)
    if (timer) clearTimeout(timer)
    timer = setTimeout(() => flush(guildId), 30)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [guildId, key])
  return (id: string | null | undefined) => (id ? userCache.get(id) ?? undefined : undefined)
}

// ---------------------------------------------------------------- temps réel

export function useLiveEvents(guildId: string | undefined, onEvent: (e: LiveEvent) => void) {
  const handler = useRef(onEvent)
  handler.current = onEvent
  const [connected, setConnected] = useState(false)

  useEffect(() => {
    if (!guildId) return
    let ws: WebSocket | null = null
    let closed = false
    let retry: ReturnType<typeof setTimeout> | null = null
    let attempts = 0
    const connect = () => {
      const proto = location.protocol === 'https:' ? 'wss' : 'ws'
      ws = new WebSocket(`${proto}://${location.host}/api/guilds/${guildId}/ws`)
      ws.onopen = () => {
        attempts = 0
        setConnected(true)
      }
      ws.onmessage = (m) => {
        try {
          const data = JSON.parse(m.data)
          if (data.type === 'event') handler.current(data.event as LiveEvent)
        } catch {
          /* message ignoré */
        }
      }
      ws.onclose = () => {
        setConnected(false)
        if (!closed) {
          attempts++
          retry = setTimeout(connect, Math.min(30000, 1000 * 2 ** attempts))
        }
      }
    }
    connect()
    return () => {
      closed = true
      if (retry) clearTimeout(retry)
      ws?.close()
    }
  }, [guildId])

  return connected
}

// ---------------------------------------------------------------- notifications (toasts)

export type Toast = { id: number; kind: 'success' | 'error' | 'info'; text: string }
const toastListeners = new Set<(t: Toast[]) => void>()
let toasts: Toast[] = []
let toastId = 0

export function toast(text: string, kind: Toast['kind'] = 'success') {
  const t = { id: ++toastId, kind, text }
  toasts = [...toasts, t]
  toastListeners.forEach((l) => l(toasts))
  setTimeout(() => {
    toasts = toasts.filter((x) => x.id !== t.id)
    toastListeners.forEach((l) => l(toasts))
  }, kind === 'error' ? 6000 : 3500)
}

export function useToasts() {
  const [list, setList] = useState<Toast[]>(toasts)
  useEffect(() => {
    toastListeners.add(setList)
    return () => {
      toastListeners.delete(setList)
    }
  }, [])
  return list
}

/** Exécute une action asynchrone avec gestion d'état et de toasts. */
export function useAction() {
  const [busy, setBusy] = useState(false)
  const run = useCallback(async <T,>(fn: () => Promise<T>, success?: string): Promise<T | undefined> => {
    setBusy(true)
    try {
      const r = await fn()
      if (success) toast(success)
      return r
    } catch (e) {
      toast(errorMessage(e), 'error')
      return undefined
    } finally {
      setBusy(false)
    }
  }, [])
  return { busy, run }
}

// ---------------------------------------------------------------- formatage

export function fmtDate(ts: number) {
  return new Date(ts * 1000).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })
}

export function fmtRelative(ts: number) {
  const diff = ts - Date.now() / 1000
  const abs = Math.abs(diff)
  const rtf = new Intl.RelativeTimeFormat('fr', { numeric: 'auto' })
  if (abs < 60) return rtf.format(Math.round(diff), 'second')
  if (abs < 3600) return rtf.format(Math.round(diff / 60), 'minute')
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), 'hour')
  return rtf.format(Math.round(diff / 86400), 'day')
}

export function fmtDuration(secs: number) {
  const d = Math.floor(secs / 86400)
  const h = Math.floor((secs % 86400) / 3600)
  const m = Math.floor((secs % 3600) / 60)
  return [d && `${d}j`, h && `${h}h`, m && `${m}min`].filter(Boolean).join(' ') || `${secs}s`
}
