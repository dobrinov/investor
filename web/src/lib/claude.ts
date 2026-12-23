// Claude reads the markets for the app: today's economic conditions for the
// Positioning screen, the latest prices of holdings and exchange rates, and
// why prices moved. It is sent no amounts, accounts or names of people: only
// the forces to rate, the symbols and currencies to price, or the price
// changes to explain. What it finds comes back for the person to accept
// before anything is saved; explanations are shown and not saved.
import { canLookUp, complete, loadSettings } from './assistant.svelte'
import { i18n } from './i18n.svelte'

export const FORCES = ['growth', 'inflation', 'real_rates', 'stress', 'dollar', 'printing'] as const
export type Force = (typeof FORCES)[number]
export interface ForceNote {
  force: Force
  why: string
  source: string
}
export interface MarketReading {
  date: string
  levels: Record<Force, number>
  notes: ForceNote[]
}

/** Whether a model that can read the web is set up (Claude Code). */
export function canRead(): boolean {
  return canLookUp(loadSettings())
}

function language(): string {
  return new Intl.DisplayNames(['en'], { type: 'language' }).of(i18n.lang) ?? i18n.lang
}

const today = () => new Date().toISOString().slice(0, 10)

/** The JSON object in a model's answer, which may be wrapped in text or a fence. */
export function jsonIn(text: string): Record<string, unknown> {
  const start = text.indexOf('{')
  const end = text.lastIndexOf('}')
  if (start < 0 || end <= start) throw new Error('Claude did not answer with the data asked for.')
  return JSON.parse(text.slice(start, end + 1)) as Record<string, unknown>
}

const web = (s: unknown): string => (typeof s === 'string' && /^https?:\/\/\S+$/.test(s.trim()) ? s.trim() : '')

const SYSTEM = 'You read public economic and market data for an investing app. You are given no personal or financial data about anyone, and you must not ask for any. Answer with JSON only.'

/** Reads today's conditions as six levels from -2 to +2, each with why and a source. */
export function readingPrompt(previous?: Record<Force, number>): string {
  return `Today is ${today()}. Rate today's economic and market conditions, as a euro-based investor holding global assets sees them, on six forces, each from -2 to +2 in steps of 0.1 (0 is normal or unchanged):
- growth: -2 sharply slowing or recession, +2 booming (GDP, PMI surveys, jobs in the US and the euro area)
- inflation: -2 falling fast or deflation, +2 rising fast (latest CPI releases and their trend against central bank targets)
- real_rates: -2 falling fast or deeply negative, +2 rising fast or high (policy rates and inflation-linked bond yields)
- stress: -2 very calm, +2 panic (VIX, credit spreads, bank or liquidity trouble)
- dollar: -2 much weaker, +2 much stronger (dollar index and EUR/USD over recent months)
- printing: 0 none, +2 heavy money printing to fund government debt (deficits, central bank bond buying, pressure on central banks)
Search the web for the latest figures first and use official or well-known sources (central banks, statistics offices, exchanges, major financial press).${previous ? ` The last reading was ${JSON.stringify(previous)}; change a level only when the data says so.` : ''}
Reply with JSON only, in this shape:
{"date": "${today()}", "levels": {"growth": 0.0, "inflation": 0.0, "real_rates": 0.0, "stress": 0.0, "dollar": 0.0, "printing": 0.0}, "notes": [{"force": "growth", "why": "one sentence with the figures you read and their dates", "source": "https://the page you read"}]}
One note for each force. Write "why" in ${language()}.`
}

/** Checks a model's reading and keeps only what fits. */
export function parseReading(text: string): MarketReading {
  const data = jsonIn(text)
  const given = (data.levels ?? {}) as Record<string, unknown>
  const levels = {} as Record<Force, number>
  for (const f of FORCES) {
    const n = Number(given[f])
    if (given[f] === undefined || given[f] === null || !Number.isFinite(n)) throw new Error(`Claude did not rate ${f}.`)
    levels[f] = Math.round(Math.max(-2, Math.min(2, n)) * 10) / 10
  }
  const notes = (Array.isArray(data.notes) ? data.notes : [])
    .map((n) => n as Record<string, unknown>)
    .filter((n) => FORCES.includes(n.force as Force) && typeof n.why === 'string' && n.why.trim())
    .map((n) => ({ force: n.force as Force, why: String(n.why).trim(), source: web(n.source) }))
  return { date: today(), levels, notes }
}

export async function readMarkets(previous?: Record<Force, number>): Promise<MarketReading> {
  const settings = loadSettings()
  if (!settings || !canLookUp(settings)) throw new Error('Reading the markets needs Claude Code.')
  return parseReading(await complete(settings, SYSTEM, readingPrompt(previous), true))
}

// --- Prices -------------------------------------------------------------------

export interface PriceAsk {
  symbol: string
  name?: string
  isin?: string
  currency: string
}
export interface FoundPrice {
  symbol: string
  price: string
  currency: string
  date: string
  source: string
}
export interface FoundRate {
  currency: string
  per_base: string
  date: string
  source: string
}

export function pricesPrompt(asks: PriceAsk[], currencies: string[], base: string): string {
  return `Today is ${today()}. Find the latest closing price of each of these listed securities, and the latest exchange rates, from public pages.
Securities (use the listing in the given currency, e.g. a fund on Xetra in EUR; prefer the exchange or the fund issuer's page): ${JSON.stringify(asks)}
${currencies.length ? `Exchange rates: units of each of ${JSON.stringify(currencies)} for one ${base}, as the ECB publishes them (prefer the ECB's reference rates).` : 'No exchange rates are needed.'}
Search the web, read the pages, and take every figure from a page you read now. Leave out anything you cannot find; never guess.
Reply with JSON only:
{"prices": [{"symbol": "VWCE", "price": "123.45", "currency": "EUR", "date": "YYYY-MM-DD the day the price is for", "source": "https://the page"}],
 "rates": [{"currency": "USD", "per_base": "1.0850", "date": "YYYY-MM-DD", "source": "https://the page"}]}`
}

const number = (s: unknown): string => {
  const text = String(s ?? '').replace(/[\s ]/g, '').replace(',', '.')
  return /^\d+(\.\d+)?$/.test(text) && Number(text) > 0 ? text : ''
}
const day = (s: unknown): string => (typeof s === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(s) && s <= today() ? s : '')

/** Keeps only prices and rates for what was asked, with a number, a day and a page. */
export function parsePrices(text: string, asks: PriceAsk[], currencies: string[]): { prices: FoundPrice[]; rates: FoundRate[] } {
  const data = jsonIn(text)
  const prices = (Array.isArray(data.prices) ? data.prices : [])
    .map((p) => p as Record<string, unknown>)
    .flatMap((p): FoundPrice[] => {
      const ask = asks.find((a) => a.symbol === p.symbol)
      const found = { symbol: String(p.symbol), price: number(p.price), currency: String(p.currency ?? '').toUpperCase(), date: day(p.date), source: web(p.source) }
      return ask && found.price && found.currency === ask.currency && found.date && found.source ? [found] : []
    })
  const rates = (Array.isArray(data.rates) ? data.rates : [])
    .map((r) => r as Record<string, unknown>)
    .flatMap((r): FoundRate[] => {
      const found = { currency: String(r.currency ?? '').toUpperCase(), per_base: number(r.per_base), date: day(r.date), source: web(r.source) }
      return currencies.includes(found.currency) && found.per_base && found.date && found.source ? [found] : []
    })
  return { prices, rates }
}

export async function lookUpPrices(asks: PriceAsk[], currencies: string[], base: string): Promise<{ prices: FoundPrice[]; rates: FoundRate[] }> {
  const settings = loadSettings()
  if (!settings || !canLookUp(settings)) throw new Error('Looking up prices needs Claude Code.')
  return parsePrices(await complete(settings, SYSTEM, pricesPrompt(asks, currencies, base), true), asks, currencies)
}

// --- Why prices moved ---------------------------------------------------------

/** A price change to explain: public facts about the security, no amounts. */
export interface ChangeAsk {
  symbol: string
  name?: string
  isin?: string
  currency: string
  from: string
  to: string
  change_pct: number
}
export interface Explanation {
  symbol: string
  /** reported: a page says it moved the price; likely: the timing and kind fit; mismatch: public prices disagree with the app's. */
  certainty: 'reported' | 'likely' | 'mismatch' | 'unclear'
  reasons: { why: string; source: string }[]
}

export function explainPrompt(asks: ChangeAsk[]): string {
  return `Today is ${today()}. For each of these listed securities, funds, metals or coins, find out why its price changed between the two dates. change_pct is the change in the given currency, worked out by the app from its own prices: ${JSON.stringify(asks)}
Search the web and read the pages first. For a company look for results, guidance, news and its sector; for a fund look at the index and the markets it holds, not the fund itself; for metals and coins at rates, the dollar and flows.
Rules:
- Only give a reason you read on a page now, about the time between those dates. Never guess and never explain with general knowledge.
- certainty is "reported" when a page says this moved the price, "likely" when the event and its timing fit but no page says so, "unclear" when you find nothing convincing; then leave reasons empty. Unclear is a good answer: small changes are often noise.
- When public prices for those dates clearly disagree with change_pct (a split, another listing or a wrong price), certainty is "mismatch": give only that as the reason, with the public prices and the page. A small difference between closing and intraday prices is not a mismatch.
- One to three reasons each, the most important first, each one sentence with the date and figures from the page. No advice and no forecasts.
Reply with JSON only, "why" in ${language()}:
{"explanations": [{"symbol": "VWCE", "certainty": "reported", "reasons": [{"why": "one sentence", "source": "https://the page you read"}]}]}`
}

/** One explanation for each change asked about; a reason without a page is dropped. */
export function parseExplanations(text: string, asks: ChangeAsk[]): Explanation[] {
  const data = jsonIn(text)
  const given = (Array.isArray(data.explanations) ? data.explanations : []).filter((e): e is Record<string, unknown> => !!e && typeof e === 'object')
  return asks.map(({ symbol }) => {
    const e = given.find((x) => x.symbol === symbol)
    const reasons = (Array.isArray(e?.reasons) ? e.reasons : [])
      .filter((r): r is Record<string, unknown> => !!r && typeof r === 'object')
      .map((r) => ({ why: typeof r.why === 'string' ? r.why.trim() : '', source: web(r.source) }))
      .filter((r) => r.why && r.source)
      .slice(0, 3)
    const certainty = !reasons.length || e?.certainty === 'unclear' ? 'unclear' : e?.certainty === 'reported' || e?.certainty === 'mismatch' ? e.certainty : 'likely'
    return { symbol, certainty, reasons: certainty === 'unclear' ? [] : reasons }
  })
}

export async function explainChanges(asks: ChangeAsk[]): Promise<Explanation[]> {
  const settings = loadSettings()
  if (!settings || !canLookUp(settings)) throw new Error('Explaining prices needs Claude Code.')
  return parseExplanations(await complete(settings, SYSTEM, explainPrompt(asks), true), asks)
}
