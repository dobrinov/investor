// The Positioning screen's figures, worked out by the core from the book.
import type { Force, ForceNote } from './claude'
import { app } from './state.svelte'

export interface PositionedHolding {
  symbol: string
  name: string
  broker: string
  kind: string
  guessed: boolean
  value: number
  share: number
  fit: number
}

export interface Move {
  kind: 'lean' | 'cover'
  amount: number
  sell: { symbol: string; name: string; kind: string; broker: string; value: number }
  buy: { kind: string; symbol: string | null; name: string | null; broker: string }
  fit_now: { before: number; after: number }
  fit_weakest: { regime: string; before: number; after: number }
}

export interface Analysis {
  forces: Force[]
  levels: number[]
  regime: string
  reading: { date: string; age_days: number; stale: boolean; by: 'claude' | 'hand'; levels: number[]; notes: ForceNote[] } | null
  stale_after_days: number
  total: number
  fit: number
  holdings: PositionedHolding[]
  unclassified: { symbol: string; name: string; value: number }[]
  left_out: { name: string; value: number }[]
  /** Money in bank accounts, which is not part of the mix. */
  bank: number
  regimes: { id: string; fit: number; levels: number[] }[]
  best: string | null
  weakest: string
  moves: Move[]
  /** A sensible amount to change a holding by at once. */
  step: number
  /** The mix after the changes tried, if any. */
  tried: Tried | null
  kinds: string[]
}

/** The mix after trying more or less of some holdings; nothing is recorded. */
export interface Tried {
  total: number
  fit: number
  /** Cash the changes take; negative when sales leave some over. */
  from_cash: number
  /** What bank accounts would have to add. */
  from_bank: number
  new_money: number
  holdings: { symbol: string; value: number; share: number }[]
  regimes: { id: string; fit: number }[]
  weakest: string
}

export const REGIME_IDS = ['goldilocks', 'boom', 'stagflation', 'recession', 'rate_shock', 'easy_money', 'panic', 'debt_printing'] as const

/** Kinds that belong together, for grouping and colour. */
export const FAMILIES: Record<string, 'stocks' | 'bonds' | 'real' | 'cash' | 'other'> = {
  world_stocks: 'stocks',
  us_stocks: 'stocks',
  europe_stocks: 'stocks',
  growth_stocks: 'stocks',
  value_stocks: 'stocks',
  small_caps: 'stocks',
  em_stocks: 'stocks',
  short_bonds: 'bonds',
  gov_bonds: 'bonds',
  long_bonds: 'bonds',
  linkers: 'bonds',
  corp_bonds: 'bonds',
  high_yield: 'bonds',
  em_bonds: 'bonds',
  real_estate: 'real',
  gold: 'real',
  commodities: 'real',
  crypto: 'other',
  trend: 'other',
  cash: 'cash',
}

export type Family = (typeof FAMILY_ORDER)[number]
export const FAMILY_ORDER = ['stocks', 'bonds', 'real', 'other', 'cash'] as const
export const familyOf = (kind: string): Family => FAMILIES[kind] ?? 'other'

/** Things by the type they belong to, in a fixed order, without empty types. */
export function byFamily<T>(list: T[], family: (x: T) => Family): { family: Family; items: T[] }[] {
  return FAMILY_ORDER.map((f) => ({ family: f, items: list.filter((x) => family(x) === f) })).filter((g) => g.items.length)
}

/** The analysis for some conditions, trying `changes` by symbol; reads only. */
export function analyse(regime = 'now', share = 5, changes: Record<string, number> = {}): Analysis | null {
  if (!app.book) return null
  return app.book.assistantCall('positioning', { regime, share, changes }, new Date().toISOString().slice(0, 10)) as Analysis
}

/** A holding's price change between two prices kept in the file. */
export interface PriceChange {
  symbol: string
  name: string
  isin: string | null
  currency: string
  from: { date: string; price: string }
  to: { date: string; price: string }
  price_pct: number
  /** The currency's own part; null in the base currency or without rates near both days. */
  currency_pct: number | null
  effect: number | null
  effect_has_currency: boolean
}
export interface PriceChanges {
  since: string
  base_currency: string
  holdings: PriceChange[]
  unknown: { symbol: string; name: string; last_price: string | null }[]
}

/** How each holding's price moved over about `days` days; reads only. */
export function priceChanges(days: number): PriceChanges | null {
  if (!app.book) return null
  return app.book.assistantCall('price_changes', { days }, new Date().toISOString().slice(0, 10)) as PriceChanges
}

/** A fit as a word key: strong, good, neutral, weak or poor. */
export function fitWord(v: number): 'strong' | 'good' | 'neutral' | 'weak' | 'poor' {
  return v > 2.5 ? 'strong' : v > 1 ? 'good' : v > -1 ? 'neutral' : v > -2.5 ? 'weak' : 'poor'
}
