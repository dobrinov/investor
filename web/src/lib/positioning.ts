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
  regimes: { id: string; fit: number; levels: number[] }[]
  best: string | null
  weakest: string
  moves: Move[]
  kinds: string[]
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

/** The analysis for some conditions; reads only. */
export function analyse(regime = 'now', share = 5): Analysis | null {
  if (!app.book) return null
  return app.book.assistantCall('positioning', { regime, share }, new Date().toISOString().slice(0, 10)) as Analysis
}

/** A fit as a word key: strong, good, neutral, weak or poor. */
export function fitWord(v: number): 'strong' | 'good' | 'neutral' | 'weak' | 'poor' {
  return v > 2.5 ? 'strong' : v > 1 ? 'good' : v > -1 ? 'neutral' : v > -2.5 ? 'weak' : 'poor'
}
