import { Loader2, X, Plus, AlertTriangle, Check, Info } from 'lucide-react'
import { type ReactNode, useEffect, useState } from 'react'
import { useToasts } from '../lib/hooks'

export function cx(...c: (string | false | null | undefined)[]) {
  return c.filter(Boolean).join(' ')
}

export function Card({ children, className, title, icon, actions, description }: {
  children: ReactNode
  className?: string
  title?: ReactNode
  icon?: ReactNode
  actions?: ReactNode
  description?: ReactNode
}) {
  return (
    <section className={cx('glass glow-border animate-slide-up rounded-2xl p-5', className)}>
      {(title || actions) && (
        <header className="mb-4 flex items-start justify-between gap-3">
          <div className="flex items-start gap-3">
            {icon && <div className="mt-0.5 rounded-xl bg-violet-500/15 p-2 text-violet-300">{icon}</div>}
            <div>
              {title && <h3 className="font-semibold text-white">{title}</h3>}
              {description && <p className="mt-0.5 text-sm text-slate-400">{description}</p>}
            </div>
          </div>
          {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
        </header>
      )}
      {children}
    </section>
  )
}

type BtnVariant = 'primary' | 'secondary' | 'danger' | 'ghost'
export function Button({ children, variant = 'primary', busy, className, icon, ...rest }: React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: BtnVariant
  busy?: boolean
  icon?: ReactNode
}) {
  const styles: Record<BtnVariant, string> = {
    primary: 'bg-gradient-to-r from-violet-600 to-blue-600 text-white shadow-lg shadow-violet-900/30 hover:from-violet-500 hover:to-blue-500',
    secondary: 'bg-ink-700 text-slate-200 hover:bg-ink-600 border border-white/5',
    danger: 'bg-red-600/90 text-white hover:bg-red-500',
    ghost: 'text-slate-300 hover:bg-white/5',
  }
  return (
    <button
      {...rest}
      disabled={rest.disabled || busy}
      className={cx(
        'inline-flex items-center justify-center gap-2 rounded-xl px-4 py-2 text-sm font-medium transition-all duration-200 active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-50',
        styles[variant],
        className,
      )}
    >
      {busy ? <Loader2 className="h-4 w-4 animate-spin" /> : icon}
      {children}
    </button>
  )
}

export function Toggle({ checked, onChange, label, description, disabled }: {
  checked: boolean
  onChange: (v: boolean) => void
  label?: ReactNode
  description?: ReactNode
  disabled?: boolean
}) {
  return (
    <label className={cx('flex cursor-pointer items-start justify-between gap-4 py-1', disabled && 'cursor-not-allowed opacity-50')}>
      {(label || description) && (
        <span>
          {label && <span className="block text-sm font-medium text-slate-200">{label}</span>}
          {description && <span className="block text-xs text-slate-400">{description}</span>}
        </span>
      )}
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cx(
          'relative mt-0.5 h-6 w-11 shrink-0 rounded-full transition-colors duration-300',
          checked ? 'bg-gradient-to-r from-violet-500 to-blue-500 shadow-[0_0_12px_rgba(139,92,246,0.5)]' : 'bg-ink-600',
        )}
      >
        <span className={cx('absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform duration-300', checked ? 'translate-x-5.5' : 'translate-x-0.5')} />
      </button>
    </label>
  )
}

export function Field({ label, hint, children, className }: { label: ReactNode; hint?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <div className={cx('space-y-1.5', className)}>
      <label className="block text-xs font-semibold uppercase tracking-wide text-slate-400">{label}</label>
      {children}
      {hint && <p className="text-xs text-slate-500">{hint}</p>}
    </div>
  )
}

const inputCls =
  'w-full rounded-xl border border-white/8 bg-ink-900/80 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-500 outline-none transition focus:border-violet-500/60 focus:ring-2 focus:ring-violet-500/20 disabled:opacity-50'

export function Input(props: React.InputHTMLAttributes<HTMLInputElement>) {
  return <input {...props} className={cx(inputCls, props.className)} />
}

export function Textarea(props: React.TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea rows={3} {...props} className={cx(inputCls, 'resize-y', props.className)} />
}

export function Select({ value, onChange, options, className, disabled }: {
  value: string
  onChange: (v: string) => void
  options: { value: string; label: string }[]
  className?: string
  disabled?: boolean
}) {
  return (
    <select value={value} disabled={disabled} onChange={(e) => onChange(e.target.value)} className={cx(inputCls, 'cursor-pointer', className)}>
      {options.map((o) => (
        <option key={o.value} value={o.value} className="bg-ink-900">
          {o.label}
        </option>
      ))}
    </select>
  )
}

export function NumberInput({ value, onChange, min, max, suffix }: { value: number; onChange: (v: number) => void; min?: number; max?: number; suffix?: string }) {
  const [text, setText] = useState(String(value))
  useEffect(() => setText(String(value)), [value])
  return (
    <div className="relative">
      <Input
        type="number"
        value={text}
        min={min}
        max={max}
        onChange={(e) => {
          setText(e.target.value)
          const n = Number(e.target.value)
          if (e.target.value !== '' && Number.isFinite(n)) onChange(n)
        }}
        onBlur={() => {
          let n = Number(text)
          if (!Number.isFinite(n) || text === '') n = value
          if (min !== undefined) n = Math.max(min, n)
          if (max !== undefined) n = Math.min(max, n)
          onChange(n)
          setText(String(n))
        }}
        className={suffix ? 'pr-14' : ''}
      />
      {suffix && <span className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-xs text-slate-500">{suffix}</span>}
    </div>
  )
}

export function ColorInput({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <div className="flex items-center gap-2">
      <input type="color" value={/^#[0-9a-f]{6}$/i.test(value) ? value : '#8b5cf6'} onChange={(e) => onChange(e.target.value)} className="h-9 w-12 cursor-pointer rounded-lg bg-transparent" />
      <Input value={value} onChange={(e) => onChange(e.target.value)} maxLength={7} className="font-mono" />
    </div>
  )
}

export function Badge({ children, tone = 'slate' }: { children: ReactNode; tone?: 'slate' | 'violet' | 'green' | 'red' | 'amber' | 'blue' }) {
  const tones = {
    slate: 'bg-slate-500/15 text-slate-300',
    violet: 'bg-violet-500/15 text-violet-300',
    green: 'bg-emerald-500/15 text-emerald-300',
    red: 'bg-red-500/15 text-red-300',
    amber: 'bg-amber-500/15 text-amber-300',
    blue: 'bg-blue-500/15 text-blue-300',
  }
  return <span className={cx('inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-medium', tones[tone])}>{children}</span>
}

export function Spinner({ label }: { label?: string }) {
  return (
    <div className="flex items-center justify-center gap-3 py-16 text-slate-400">
      <Loader2 className="h-5 w-5 animate-spin text-violet-400" />
      {label ?? 'Chargement…'}
    </div>
  )
}

export function ErrorBox({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div className="flex items-center justify-between gap-3 rounded-xl border border-red-500/30 bg-red-500/10 p-4 text-sm text-red-200">
      <span className="flex items-center gap-2">
        <AlertTriangle className="h-4 w-4" />
        {message}
      </span>
      {onRetry && (
        <Button variant="secondary" onClick={onRetry}>
          Réessayer
        </Button>
      )}
    </div>
  )
}

export function Empty({ icon, title, children }: { icon: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-2 py-12 text-center">
      <div className="rounded-2xl bg-violet-500/10 p-3 text-violet-300">{icon}</div>
      <p className="font-medium text-slate-200">{title}</p>
      {children && <div className="max-w-md text-sm text-slate-400">{children}</div>}
    </div>
  )
}

export function Modal({ open, onClose, title, children, footer, wide }: {
  open: boolean
  onClose: () => void
  title: string
  children: ReactNode
  footer?: ReactNode
  wide?: boolean
}) {
  useEffect(() => {
    if (!open) return
    const h = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', h)
    return () => window.removeEventListener('keydown', h)
  }, [open, onClose])
  if (!open) return null
  return (
    <div className="animate-fade-in fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onMouseDown={onClose}>
      <div className={cx('glass animate-slide-up max-h-[90vh] w-full overflow-y-auto rounded-2xl p-6', wide ? 'max-w-3xl' : 'max-w-lg')} onMouseDown={(e) => e.stopPropagation()}>
        <div className="mb-4 flex items-center justify-between">
          <h3 className="text-lg font-semibold text-white">{title}</h3>
          <button onClick={onClose} className="rounded-lg p-1 text-slate-400 hover:bg-white/5 hover:text-white" aria-label="Fermer">
            <X className="h-5 w-5" />
          </button>
        </div>
        <div className="space-y-4">{children}</div>
        {footer && <div className="mt-6 flex justify-end gap-2">{footer}</div>}
      </div>
    </div>
  )
}

export function Confirm({ open, onClose, onConfirm, title, message, confirmLabel = 'Confirmer', busy, danger = true }: {
  open: boolean
  onClose: () => void
  onConfirm: () => void
  title: string
  message: ReactNode
  confirmLabel?: string
  busy?: boolean
  danger?: boolean
}) {
  return (
    <Modal
      open={open}
      onClose={onClose}
      title={title}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant={danger ? 'danger' : 'primary'} busy={busy} onClick={onConfirm}>
            {confirmLabel}
          </Button>
        </>
      }
    >
      <p className="text-sm text-slate-300">{message}</p>
    </Modal>
  )
}

/** Saisie d'une liste de chaînes (mots, domaines, emojis). */
export function TagInput({ value, onChange, placeholder, max = 500 }: { value: string[]; onChange: (v: string[]) => void; placeholder?: string; max?: number }) {
  const [text, setText] = useState('')
  const add = () => {
    const items = text.split(',').map((s) => s.trim()).filter(Boolean)
    if (!items.length) return
    onChange([...new Set([...value, ...items])].slice(0, max))
    setText('')
  }
  return (
    <div className="space-y-2">
      <div className="flex gap-2">
        <Input value={text} placeholder={placeholder} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && (e.preventDefault(), add())} />
        <Button type="button" variant="secondary" onClick={add} icon={<Plus className="h-4 w-4" />}>
          Ajouter
        </Button>
      </div>
      {value.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {value.map((v) => (
            <span key={v} className="inline-flex items-center gap-1 rounded-lg bg-ink-700 px-2 py-1 text-xs text-slate-200">
              {v}
              <button type="button" onClick={() => onChange(value.filter((x) => x !== v))} className="text-slate-400 hover:text-red-300" aria-label={`Retirer ${v}`}>
                <X className="h-3 w-3" />
              </button>
            </span>
          ))}
        </div>
      )}
    </div>
  )
}

export function Stat({ label, value, icon, tone = 'violet', sub }: { label: string; value: ReactNode; icon: ReactNode; tone?: 'violet' | 'blue' | 'green' | 'red' | 'amber' | 'pink'; sub?: ReactNode }) {
  const tones = {
    violet: 'from-violet-500/25 to-violet-500/5 text-violet-300',
    blue: 'from-blue-500/25 to-blue-500/5 text-blue-300',
    green: 'from-emerald-500/25 to-emerald-500/5 text-emerald-300',
    red: 'from-red-500/25 to-red-500/5 text-red-300',
    amber: 'from-amber-500/25 to-amber-500/5 text-amber-300',
    pink: 'from-pink-500/25 to-pink-500/5 text-pink-300',
  }
  return (
    <div className="glass glow-border animate-slide-up rounded-2xl p-4 transition-transform duration-300 hover:-translate-y-0.5">
      <div className="flex items-center justify-between">
        <p className="text-xs font-medium uppercase tracking-wide text-slate-400">{label}</p>
        <div className={cx('rounded-xl bg-gradient-to-br p-2', tones[tone])}>{icon}</div>
      </div>
      <p className="mt-2 text-2xl font-bold text-white">{value}</p>
      {sub && <p className="mt-0.5 text-xs text-slate-400">{sub}</p>}
    </div>
  )
}

export function Tabs<T extends string>({ tabs, value, onChange }: { tabs: { id: T; label: string; icon?: ReactNode }[]; value: T; onChange: (v: T) => void }) {
  return (
    <div className="flex flex-wrap gap-1 rounded-2xl border border-white/5 bg-ink-900/60 p-1">
      {tabs.map((t) => (
        <button
          key={t.id}
          onClick={() => onChange(t.id)}
          className={cx(
            'inline-flex items-center gap-2 rounded-xl px-3.5 py-2 text-sm font-medium transition-all',
            value === t.id ? 'bg-gradient-to-r from-violet-600/80 to-blue-600/80 text-white shadow' : 'text-slate-400 hover:bg-white/5 hover:text-slate-200',
          )}
        >
          {t.icon}
          {t.label}
        </button>
      ))}
    </div>
  )
}

export function PageHeader({ title, description, icon, actions }: { title: string; description: string; icon: ReactNode; actions?: ReactNode }) {
  return (
    <div className="animate-fade-in mb-6 flex flex-wrap items-end justify-between gap-4">
      <div className="flex items-center gap-4">
        <div className="rounded-2xl bg-gradient-to-br from-violet-600 to-blue-600 p-3 text-white shadow-lg shadow-violet-900/40">{icon}</div>
        <div>
          <h1 className="text-2xl font-bold text-white">{title}</h1>
          <p className="text-sm text-slate-400">{description}</p>
        </div>
      </div>
      {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
    </div>
  )
}

/** Barre d'enregistrement flottante affichée quand une section a des modifications. */
export function SaveBar({ dirty, saving, onSave, onReset }: { dirty: boolean; saving: boolean; onSave: () => void; onReset: () => void }) {
  if (!dirty) return null
  return (
    <div className="animate-slide-up fixed bottom-6 left-1/2 z-40 flex -translate-x-1/2 items-center gap-4 rounded-2xl border border-violet-500/30 bg-ink-850/95 px-5 py-3 shadow-2xl shadow-violet-900/40 backdrop-blur lg:left-[calc(50%+8rem)]">
      <span className="text-sm text-slate-200">Modifications non enregistrées</span>
      <Button variant="ghost" onClick={onReset} disabled={saving}>
        Annuler
      </Button>
      <Button onClick={onSave} busy={saving} icon={<Check className="h-4 w-4" />}>
        Enregistrer
      </Button>
    </div>
  )
}

export function Toaster() {
  const list = useToasts()
  return (
    <div className="pointer-events-none fixed right-4 top-4 z-[60] flex w-80 flex-col gap-2">
      {list.map((t) => (
        <div
          key={t.id}
          className={cx(
            'animate-slide-up pointer-events-auto flex items-start gap-2 rounded-xl border px-4 py-3 text-sm shadow-xl backdrop-blur',
            t.kind === 'success' && 'border-emerald-500/30 bg-emerald-950/90 text-emerald-100',
            t.kind === 'error' && 'border-red-500/30 bg-red-950/90 text-red-100',
            t.kind === 'info' && 'border-blue-500/30 bg-blue-950/90 text-blue-100',
          )}
        >
          {t.kind === 'success' ? <Check className="mt-0.5 h-4 w-4 shrink-0" /> : t.kind === 'error' ? <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" /> : <Info className="mt-0.5 h-4 w-4 shrink-0" />}
          <span>{t.text}</span>
        </div>
      ))}
    </div>
  )
}

export function Grid({ children, cols = 2 }: { children: ReactNode; cols?: 2 | 3 | 4 }) {
  const c = { 2: 'md:grid-cols-2', 3: 'md:grid-cols-3', 4: 'md:grid-cols-2 xl:grid-cols-4' }[cols]
  return <div className={cx('grid grid-cols-1 gap-4', c)}>{children}</div>
}
