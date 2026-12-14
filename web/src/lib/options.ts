// Investment plans side by side. The CFO writes two to four options as a
// ```options block; the app simulates each with the same 1,000 market
// futures (the `project` tool), so the person can compare them, adjust the
// trades and pick one, which is saved as an investment plan.
import type { Snapshot } from './core'
import { app } from './state.svelte'

export interface OptionStep {
  side: 'buy' | 'sell'
  broker: string
  symbol: string
  name?: string
  amount: string
  currency: string
  /** YYYY-MM-DD; none means now. */
  when?: string
  note?: string
  /** Expectations for something other than the usual mix, in percent a year. */
  asset?: { real_return: number; volatility: number }
}

export interface PlanOption {
  name: string
  summary: string
  pros: string[]
  cons: string[]
  /** Invest this every month instead of the plan's monthly amount. */
  monthly?: string
  steps: OptionStep[]
}

export interface Options {
  title: string
  years: number
  options: PlanOption[]
}

export interface Result {
  years: number[]
  middle: number[]
  bad: number[]
  good: number[]
  /** Bad case after one year, against today. */
  firstYearBad: number
  /** Cash these trades need beyond what is held, when they need more. */
  short: number
}

export interface Comparison {
  baseline: Result
  options: Result[]
}

const text = (v: unknown) => (typeof v === 'string' ? v.trim() : typeof v === 'number' ? String(v) : '')
const list = (v: unknown) => (Array.isArray(v) ? v.map(text).filter(Boolean).slice(0, 5) : [])
const positive = (v: string) => Number(v) > 0 && Number.isFinite(Number(v))

function step(raw: unknown): OptionStep | null {
  const r = (raw ?? {}) as Record<string, unknown>
  const units = Number(r.units)
  const price = Number(r.price)
  const amount = text(r.amount) || (units > 0 && price > 0 ? String(+(units * price).toFixed(2)) : '')
  if (!text(r.symbol) || !text(r.broker) || !positive(amount)) return null
  const a = r.asset as Record<string, unknown> | undefined
  const asset = a && Number.isFinite(Number(a.real_return)) && Number(a.volatility) >= 0 ? { real_return: Number(a.real_return), volatility: Number(a.volatility) } : undefined
  return {
    side: r.side === 'sell' ? 'sell' : 'buy',
    broker: text(r.broker),
    symbol: text(r.symbol).toUpperCase(),
    ...(text(r.name) ? { name: text(r.name) } : {}),
    amount,
    currency: text(r.currency).toUpperCase(),
    ...(/^\d{4}-\d{2}-\d{2}$/.test(text(r.when)) ? { when: text(r.when) } : {}),
    ...(text(r.note) ? { note: text(r.note) } : {}),
    ...(asset ? { asset } : {}),
  }
}

/** The options in a block, or null when it is not one we can show. */
export function options(json: string): Options | null {
  try {
    const data = JSON.parse(json) as Record<string, unknown>
    const raw = Array.isArray(data) ? data : data?.options
    if (!Array.isArray(raw)) return null
    const out = raw
      .map((o: Record<string, unknown>) => ({
        name: text(o?.name),
        summary: text(o?.summary),
        pros: list(o?.pros),
        cons: list(o?.cons),
        ...(positive(text(o?.monthly)) ? { monthly: text(o?.monthly) } : {}),
        steps: (Array.isArray(o?.steps) ? o.steps : []).map(step).filter((s): s is OptionStep => !!s),
      }))
      .filter((o) => o.name)
      .slice(0, 4)
    if (out.length < 2) return null
    const years = Math.round(Number((data as { years?: unknown }).years))
    return { title: text((data as { title?: unknown }).title), years: years >= 1 && years <= 40 ? years : 20, options: out }
  } catch {
    return null
  }
}

/** Today's rate to the base currency, or null when there is none. */
export function toBase(s: Snapshot, amount: number, currency: string): number | null {
  const base = s.settings.base_currency
  if (!currency || currency === base) return amount
  const fx = s.fx.find(([c]) => c === currency)?.[1]
  return fx ? amount * Number(fx.rate) : null
}

const month = (iso?: string) => iso?.slice(0, 7)

/** The option as moves for the simulation: buys use cash already held. */
export function moves(s: Snapshot, o: PlanOption, today = new Date().toISOString().slice(0, 10)): Record<string, unknown>[] {
  const out: Record<string, unknown>[] = []
  for (const st of o.steps) {
    // A sale only turns holdings into cash, which the simulation does not
    // tell apart; buys are what change the outcome.
    if (st.side !== 'buy') continue
    const amount = toBase(s, Number(st.amount), st.currency || s.settings.base_currency)
    if (amount === null || !(amount > 0)) continue
    const start = month(st.when)
    out.push({ kind: 'lump', amount: amount.toFixed(2), from_cash: true, ...(start && start > month(today)! ? { start } : {}), ...(st.asset ? { asset: { real_return: String(st.asset.real_return), volatility: String(st.asset.volatility) } } : {}) })
  }
  if (o.monthly) out.push({ kind: 'monthly', amount: o.monthly })
  return out
}

interface Year {
  year: number
  bad_case_p10: number
  middle_p50: number
  good_case_p90: number
}
interface Projection {
  plan: { by_year: Year[] }
  with_moves?: { by_year: Year[] } | null
  moves_short_of_cash?: { wanted: number; available: number }[]
}

function result(by: Year[], short = 0): Result {
  return {
    years: by.map((y) => y.year),
    middle: by.map((y) => y.middle_p50),
    bad: by.map((y) => y.bad_case_p10),
    good: by.map((y) => y.good_case_p90),
    firstYearBad: (by[1]?.bad_case_p10 ?? by[0]?.bad_case_p10 ?? 0) - (by[0]?.middle_p50 ?? 0),
    short,
  }
}

/** Simulates every option, and the plan without them, over the same futures. */
export async function compare(s: Snapshot, block: { years: number; options: PlanOption[] }): Promise<Comparison> {
  let baseline: Result | null = null
  const out: Result[] = []
  for (const o of block.options) {
    const p = (await app.assistantCall('project', { years: block.years, yearly: true, moves: moves(s, o) })) as Projection
    baseline ??= result(p.plan.by_year)
    const short = (p.moves_short_of_cash ?? []).reduce((sum, c) => sum + Math.max(0, c.wanted - c.available), 0)
    out.push(result((p.with_moves ?? p.plan).by_year, short))
  }
  return { baseline: baseline!, options: out }
}

/** The same buys in `parts` equal monthly trades, from the first one's date. */
export function split(o: PlanOption, parts: number, today = new Date().toISOString().slice(0, 10)): OptionStep[] {
  const groups = new Map<string, OptionStep & { total: number }>()
  const rest: OptionStep[] = []
  for (const st of o.steps) {
    if (st.side !== 'buy') {
      rest.push(st)
      continue
    }
    const key = `${st.broker}|${st.symbol}|${st.currency}`
    const g = groups.get(key)
    if (g) {
      g.total += Number(st.amount)
      if (st.when && (!g.when || st.when < g.when)) g.when = st.when
    } else groups.set(key, { ...st, total: Number(st.amount) })
  }
  const n = Math.max(1, Math.min(36, Math.round(parts)))
  const out: OptionStep[] = [...rest]
  for (const g of groups.values()) {
    const { total, ...first } = g
    const start = new Date(`${first.when ?? today}T12:00:00Z`)
    const each = Math.floor((total / n) * 100) / 100
    for (let i = 0; i < n; i++) {
      const d = new Date(start)
      d.setUTCMonth(d.getUTCMonth() + i)
      // The last part takes what rounding left over.
      const amount = i === n - 1 ? total - each * (n - 1) : each
      out.push({ ...first, amount: amount.toFixed(2), when: d.toISOString().slice(0, 10) })
    }
  }
  return out
}

export const OPTIONS_GUIDE = `When you propose how to invest (once you know enough about the person), give two to four real alternatives the app can compare: put them in a fenced block, three backticks and the word options, then JSON, then three backticks:
{"title": "Investing the 19,950 GBP", "years": 20, "options": [{"name": "All at once", "summary": "one line on the idea", "pros": ["…"], "cons": ["…"], "steps": [{"side": "buy", "broker": "IBKR", "symbol": "VWCE", "amount": "23000", "currency": "EUR", "when": "YYYY-MM-DD"}]}, {"name": "In 6 monthly parts", …}]}
Each step is a trade like in save_investment (amount in the trade's currency, when it is meant to happen). For something that behaves unlike a broad share fund (bonds, money market, gold), add "asset": {"real_return": 1.5, "volatility": 5} in percent a year above inflation. "monthly" (optional, base currency) replaces the monthly investing amount. The app simulates each option against doing nothing with the same market futures, draws them, lets the person adjust the trades and choose one, and saves the chosen one as an investment plan: do not also call save_investment for it. Before the block, say in a few lines how the options differ; keep the option names short.`
