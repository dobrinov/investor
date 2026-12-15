// What needs the person, worked out by the app from the books: the Overview
// lists it under "Your CFO noticed" and the sidebar counts it.
import type { Snapshot } from './core'
import { t } from './i18n.svelte'

export const STALE_DAYS = 7
// A loan dearer than this costs more than investing is likely to earn.
const HIGH_RATE = 0.06

export type Level = 'high' | 'soon'

export type Noticed =
  | { id: string; level: Level; text: string; kind: 'price'; broker: string; symbol: string }
  | { id: string; level: Level; text: string; kind: 'debt' }
  | { id: string; level: Level; text: string; kind: 'rate'; currency: string }

export const ageDays = (iso: string, today = new Date().toISOString().slice(0, 10)): number => Math.floor((Date.parse(today) - Date.parse(iso)) / 86_400_000)

/** Currencies that need a rate to show values in the base currency. */
export function currenciesNeeded(s: Snapshot): string[] {
  const base = s.settings.base_currency
  return [...new Set([...s.valuations.map((v) => v.quote?.price.currency), ...s.cash.map((c) => c.currency), ...s.private.map((p) => p.currency)])].filter(
    (c): c is string => !!c && c !== base,
  )
}

export function noticed(s: Snapshot): Noticed[] {
  const rates = new Map(s.fx)
  const traded = s.valuations.filter((v) => v.broker !== 'PHYSICAL')
  const items: Noticed[] = [
    ...s.debts
      .filter((d) => Number(d.owed) > 0 && Number(d.rate ?? 0) >= HIGH_RATE)
      .map((d): Noticed => ({ id: `debt-rate:${d.id}`, level: 'high', kind: 'debt', text: t('overview.attn.debtRate', { name: d.name, rate: `${+(Number(d.rate) * 100).toFixed(2)}%` }) })),
    ...s.debts
      .filter((d) => Number(d.owed) > 0 && d.monthly && d.months_left === undefined)
      .map((d): Noticed => ({ id: `debt-never:${d.id}`, level: 'high', kind: 'debt', text: t('overview.attn.debtNever', { name: d.name }) })),
    ...currenciesNeeded(s)
      .filter((c) => !rates.has(c))
      .map((c): Noticed => ({ id: `fx:${c}`, level: 'high', kind: 'rate', currency: c, text: t('overview.attn.noRate', { currency: c }) })),
    ...traded.flatMap((v): Noticed[] => {
      const id = `p:${v.broker}:${v.symbol}`
      if (!v.quote) return [{ id, level: 'high', kind: 'price', broker: v.broker, symbol: v.symbol, text: t('overview.attn.noPrice', { symbol: v.symbol }) }]
      const days = ageDays(v.quote.date)
      return days > STALE_DAYS ? [{ id, level: 'soon', kind: 'price', broker: v.broker, symbol: v.symbol, text: t('overview.attn.stale', { symbol: v.symbol, days }) }] : []
    }),
  ]
  return items
}
