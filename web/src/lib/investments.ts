// Investment plans are saved through the same tool the assistant uses, so the
// app and the assistant check them the same way.
import type { Investment, PlannedTrade } from './core'
import { app } from './state.svelte'

type Draft = Omit<Investment, 'id' | 'created'> & { id?: string }

const optional = (v: string | null | undefined) => (v === null || v === undefined || String(v).trim() === '' ? undefined : String(v).trim())

function stepArgs(s: PlannedTrade): Record<string, unknown> {
  return {
    id: optional(s.id),
    side: s.side,
    broker: s.broker,
    symbol: s.symbol,
    name: optional(s.name),
    isin: optional(s.isin),
    units: optional(s.units),
    amount: optional(s.amount),
    currency: optional(s.currency),
    price: optional(s.price),
    when: optional(s.when),
    note: s.note ?? '',
    checked: !!s.checked,
    entry: optional(s.entry),
  }
}

/** Saves a plan (new without an id) and returns it as stored. */
export async function savePlan(plan: Draft, done?: boolean): Promise<Investment> {
  const out = (await app.assistantCall('save_investment', {
    id: optional(plan.id),
    name: plan.name,
    note: plan.note ?? '',
    steps: plan.steps.map(stepArgs),
    ...(done === undefined ? {} : { done }),
  })) as { saved: Investment }
  return out.saved
}

export async function removePlan(id: string): Promise<void> {
  await app.assistantCall('remove_investment', { id })
}

/** Ticks a step off, with the entry that records it when there is one. */
export async function checkStep(plan: Investment, stepId: string, checked: boolean, entry?: string): Promise<void> {
  await savePlan({ ...plan, steps: plan.steps.map((s) => (s.id === stepId ? { ...s, checked, ...(entry ? { entry } : {}) } : s)) })
}

/** Opens a web page in the browser: through the desktop app, or a new tab. */
export function openLink(url: string): void {
  const invoke = (window as unknown as { __TAURI_INTERNALS__?: { invoke: (c: string, a?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__?.invoke
  if (invoke) void invoke('open_url', { url })
  else window.open(url, '_blank', 'noopener,noreferrer')
}
