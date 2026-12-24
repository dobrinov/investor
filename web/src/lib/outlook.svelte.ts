// Claude's outlook, simulations and the prediction log. The core builds every
// request, decides whether it may read the web, checks each answer and does
// all arithmetic; this file only carries text to Claude Code and back.
import { askClaudeCode, claudeCodeModel, stopClaudeCode } from './assistant.svelte'
import { whole } from './format'
import { i18n, t } from './i18n.svelte'
import { app } from './state.svelte'

/** Chances and shares are hundredths of a percent: 10000 is 100%. */
export interface Step {
  why: string
  points: number
  findings?: string[]
}
export interface View {
  question: string
  start: number
  from_record: boolean
  years: string
  start_why: string
  steps: Step[]
  little_data: number
  chance: number
  /** What it depends on most; empty before 0.21.0. */
  decides?: string
}
export type Action = 'hold' | 'sell_part' | 'sell_all' | 'buy_more'
export interface Suggestion {
  symbol: string
  name: string
  kind: string
  new: boolean
  share_now: number
  share_suggested: number
  /** Where money added each month should bring it. */
  aim?: number
  action: Action
  short?: View
  long?: View
  held_since?: string
  cost?: number
  with_others: { symbol: string; why: string }[]
  why: string
}
export interface Finding {
  id: string
  text: string
  url: string
  read_on: string
}
export interface Outcome {
  text: string
  chance: number
  effects: { symbol: string; direction: 'helps' | 'hurts'; size: 'small' | 'medium' | 'large' }[]
  on_mix: number
}
export interface WatchDate {
  date: string
  what: string
  finding: string
  why: string
  act?: string
  outcomes: Outcome[]
}
/** Something without a fixed day that decides how the whole period goes. */
export interface Driver {
  id: string
  title: string
  why: string
  act: string
  from_year: number
  to_year: number
  findings: string[]
  outcomes: Outcome[]
}
export interface Prediction extends View {
  id: string
  settles: string
  rule: string
  symbols: string[]
  against: string[]
  change_mind: string
}
export interface Notice {
  id: string
  kind: 'warning' | 'idea'
  title: string
  text: string
  symbols: string[]
  findings: string[]
}
export interface Talk {
  about: string
  question: string
  answer: string
  url?: string
}
export interface Band {
  month: number
  p10: number
  p50: number
  p90: number
}
export interface Result {
  start: number
  months: number
  bands: Band[]
  unchanged: Band[]
  same: boolean
  beats: number | null
  average: number
  likelihood: number | null
  likelihood_assumed: boolean
  costs: { commission: number; gap: number; fund: number; tax: number; total: number; fund_unknown: string[]; tax_unknown: string[] }
  tax_verified: boolean
  estimated: string[]
  sources: string[]
}
export interface Outlook {
  id: string
  made: string
  horizon_years: number
  verdict: string
  reason: string
  parts: number
  findings: Finding[]
  suggestions: Suggestion[]
  dates: WatchDate[]
  predictions: Prediction[]
  notes: Notice[]
  /** Something to do with part of the money in bank accounts. */
  bank_idea?: { symbol: string; name: string; part: number; why: string }
  ahead_short?: { title: string; text: string }
  ahead_long?: { title: string; text: string }
  drivers?: Driver[]
  changes?: { direction: 'better' | 'worse' | 'same'; text: string }[]
  since?: string
  /** Ways each period could go that rule each other out, most likely first. */
  scenarios?: Simulation[]
  talks: Talk[]
  stale: boolean
  hold_everything: boolean
  long: Result | null
  year: Result | null
}
export interface Condition {
  text: string
  date: string
  chance: number
  shift_yes: number[]
  shift_no: number[]
  set: 'yes' | 'no' | 'either'
}
export interface Simulation {
  id: string
  name: string
  shares: Record<string, number>
  kinds?: Record<string, string>
  conditions?: Condition[]
  months: number
  parts: number
  commission: string
  gap: number
  joint?: number
  summary?: { text: string; basis: string; made: string }
  summary_stale?: boolean
  by: 'claude' | 'hand'
  /** The outlook this is an unchanged scenario of. */
  outlook?: string
}
export interface LogSettings {
  on: boolean
  simulations: boolean
  talks: boolean
  amounts: boolean
}
export interface HeldShare {
  symbol: string
  name: string
  kind: string
  broker: string
  share: number
  value: number
  cost: { bp: number; url?: string } | null
}
export interface OutlookState {
  total: number
  holdings: HeldShare[]
  left_out: string[]
  /** Money in bank accounts, which no share includes. */
  bank: number
  /** Added each month, in the base currency. */
  monthly: number
  /** Where the next months' money goes, and the mix after it. */
  next: { months: { month: string; symbol: string; amount: number }[]; after: { symbol: string; share: number }[] } | null
  outlook: Outlook | null
  horizons: number[]
  simulations: Simulation[]
  most_simulations: number
  pick: { simulation: string; why: string; stale: boolean } | null
  instructions: { number: number; text: string; change: string; why: string; accepted: string; active: boolean }[]
  log: LogSettings
  consent: boolean
  sent: { names: string[]; share: { symbol: string; share: number; bought: string | null; gain: number | null } | null; country: string; additions: number | null }
}
export interface LogEntry {
  id: string
  kind: string
  made: string
  question?: string
  settles?: string
  rule?: string
  start?: number
  start_why?: string
  start_from_record?: boolean
  years_of_record?: number
  chance?: number
  adjustments?: { why: string; points: number }[]
  against?: string[]
  change_mind?: string
  read?: { id: string; text: string; url: string; read_on: string }[]
  scored?: boolean
  instructions?: string
  model?: string
}
export interface TrackRecord {
  entries: LogEntry[]
  skipped: number
  record: {
    settled: number
    enough: number
    due: string[]
    states: Record<string, 'yes' | 'no' | 'void' | 'due' | 'open'>
    score: { claude: number; history: number; even: number; right: number; expected: number; groups: { from: number; count: number; expected: number; came_true: number }[] } | null
  }
  by_prices: Record<string, { result: 'yes' | 'no'; symbol: string; change: number; versus: string | null; versus_change: number | null }>
}

const today = () => new Date().toISOString().slice(0, 10)
/** Unique, and readable in the log: the time to the second. */
const stampNow = () => new Date().toISOString().slice(0, 19).replace(/[-:]/g, '').replace('T', '-')

/** Reads through the core; nothing in the file changes. */
export function read<T>(name: string, args: unknown = {}): T {
  if (!app.book) throw new Error('no file is open')
  return app.book.outlookCall(name, args, stampNow(), today()) as T
}

/** Everything the page shows; worked out again when the file changes. */
export function loadOutlook(): OutlookState | null {
  return app.book ? read<OutlookState>('state') : null
}

// The same inputs give the same results, so each is worked out once per file state.
let cacheFor: unknown
let cache = new Map<string, Result>()
export function simulate(s: Simulation): Result {
  if (cacheFor !== app.snapshot) {
    cacheFor = app.snapshot
    cache = new Map()
  }
  const { id: _, name: _name, summary: _summary, summary_stale: _stale, by: _by, outlook: _outlook, ...inputs } = s
  const key = JSON.stringify(inputs)
  const known = cache.get(key)
  if (known) return known
  const result = read<Result>('simulate', { simulation: clean(s) })
  cache.set(key, result)
  return result
}

/** A simulation as the core stores it, with any name while one is typed. */
export function clean(s: Simulation): Simulation {
  const { summary_stale: _, ...rest } = s
  return { ...rest, name: s.name.trim() || '—' }
}

// --- Asking -------------------------------------------------------------------

type Kind = 'read' | 'advise' | 'scenarios' | 'simulate' | 'summarise' | 'ask' | 'look_up' | 'settle' | 'improve'

export class Stopped extends Error {}

/** One conversation with Claude at a time per place, with its state for the page. */
export class Asking {
  step = $state<Kind | null>(null)
  error = $state('')
  /** The last answer that was refused, for the person to look at. */
  refused = $state('')
  private id = ''

  get busy(): boolean {
    return this.step !== null
  }

  /** Builds the request in the core, asks, and has the core check the answer;
   * a refused answer is sent back once with the reason. */
  private async one<T>(kind: Kind, args: unknown): Promise<T> {
    const id = this.id
    const request = read<{ web: boolean; system: string; prompt: string }>('request', { kind, args })
    let prompt = request.prompt
    for (let attempt = 0; ; attempt++) {
      this.step = kind
      const answer = await askClaudeCode(id, request.system, prompt, request.web)
      if (this.id !== id) throw new Stopped()
      try {
        return read<T>('receive', { kind, args, answer })
      } catch (e) {
        if (attempt > 0) {
          this.refused = answer
          throw e
        }
        prompt = `${request.prompt}\n\nYour last answer was refused: ${e instanceof Error ? e.message : String(e)} Send the whole answer again, corrected.`
      }
    }
  }

  /** Runs `work`; returns undefined when it failed or was stopped. */
  async run<T>(work: (one: <R>(kind: Kind, args: unknown) => Promise<R>) => Promise<T>): Promise<T | undefined> {
    if (this.busy) return undefined
    const id = crypto.randomUUID()
    const book = app.book
    this.id = id
    this.error = this.refused = ''
    try {
      return await work(async (kind, args) => {
        const out = await this.one<never>(kind, args)
        // Another file may have been opened meanwhile.
        if (app.book !== book) throw new Stopped()
        return out
      })
    } catch (e) {
      if (this.id === id && !(e instanceof Stopped)) this.error = e instanceof Error ? e.message : String(e)
      return undefined
    } finally {
      if (this.id === id) this.step = null
    }
  }

  stop(): void {
    const id = this.id
    this.id = ''
    this.step = null
    void stopClaudeCode(id).catch(() => {})
  }
}

/** What an outlook being made is doing now. */
export const stepName = (step: Kind | null) => (step === 'read' ? 'ol.step1' : step === 'scenarios' ? 'ol.step3' : 'ol.step2')

/** The outlook itself: kept here so leaving the screen does not stop it. */
export const outlookAsking = new Asking()

/** Why there are no new scenarios; the outlook itself is kept. */
export const scenarioState = $state({ error: '' })

type One = <R>(kind: Kind, args: unknown) => Promise<R>
async function buildScenarios(one: One): Promise<void> {
  scenarioState.error = ''
  const scenarios = await one<Simulation[]>('scenarios', {})
  await app.outlookWrite('keep_scenarios', { scenarios })
  for (const x of scenarios) await record('simulation', { id: x.id })
}

/** Scenarios for the outlook there is. */
export async function askForScenarios(): Promise<void> {
  await outlookAsking.run(async (one) => {
    try {
      await buildScenarios(one)
    } catch (e) {
      if (e instanceof Stopped) throw e
      scenarioState.error = e instanceof Error ? e.message : String(e)
    }
  })
}

/** `onkept` runs once the outlook is there; its scenarios follow, and if
 * they fail or are stopped the outlook stays. */
export async function askForOutlook(horizon_years: number, onkept: () => void): Promise<void> {
  scenarioState.error = ''
  await outlookAsking.run(async (one) => {
    const findings = await one<{ costs: unknown }>('read', {})
    const outlook = await one<Outlook>('advise', { horizon_years, findings })
    await app.outlookWrite('keep', { outlook, costs: findings.costs })
    await record('outlook')
    onkept()
    try {
      await buildScenarios(one)
    } catch (e) {
      if (e instanceof Stopped) throw e
      scenarioState.error = e instanceof Error ? e.message : String(e)
    }
  })
}

// --- The prediction log ---------------------------------------------------------

type Invoke = (command: string, args?: unknown) => Promise<unknown>
const native = (): Invoke | undefined => (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } }).__TAURI_INTERNALS__?.invoke

/** Entries not written yet, and why. */
export const logState = $state<{ waiting: string[]; problem: '' | 'unsaved' | 'failed'; detail: string; version: number }>({ waiting: [], problem: '', detail: '', version: 0 })
let waitingFor: unknown

/** Writes an event to the log when it is on. Never throws: a log that cannot
 * be written must not hide what it records. */
export async function record(event: string, more: Record<string, unknown> = {}): Promise<void> {
  if (app.example) return
  try {
    const model = await claudeCodeModel().catch(() => undefined)
    const lines = read<string[]>('log_lines', { event, now: new Date().toISOString().replace(/\.\d+Z$/, 'Z'), model, ...more })
    if (!lines.length) return
    if (waitingFor !== app.book) logState.waiting = []
    waitingFor = app.book
    logState.waiting.push(...lines)
    await writeWaiting()
  } catch (e) {
    logState.problem = 'failed'
    logState.detail = e instanceof Error ? e.message : String(e)
  }
}

export async function writeWaiting(): Promise<void> {
  if (!logState.waiting.length || waitingFor !== app.book) return
  if (!app.path) {
    logState.problem = 'unsaved'
    return
  }
  const lines = [...logState.waiting]
  try {
    await native()!('append_log', { invest: app.path, lines })
    logState.waiting = logState.waiting.slice(lines.length)
    logState.problem = ''
    logState.version++
  } catch (e) {
    logState.problem = 'failed'
    logState.detail = e instanceof Error ? e.message : String(e)
  }
}
app.afterSave.push(() => void writeWaiting())

/** The log beside the open file; null when there is none. */
export async function readLog(): Promise<TrackRecord | null> {
  const invoke = native()
  if (!invoke || !app.path) return null
  const log = (await invoke('read_log', { invest: app.path })) as string | null
  return log === null ? null : read<TrackRecord>('log_read', { log })
}

export async function deleteLog(): Promise<void> {
  if (app.path) await native()?.('delete_log', { invest: app.path })
  logState.waiting = []
  logState.problem = ''
  logState.version++
}

export const logName = () => `${app.fileName}.log`

// --- Words and numbers ------------------------------------------------------------

/** Hundredths of a percent as a percentage. */
export function pct(bp: number, digits = 0): string {
  return `${new Intl.NumberFormat(i18n.lang, { maximumFractionDigits: digits }).format(bp / 100)}%`
}
/** A step of a chance, with its sign. */
export function points(bp: number): string {
  return `${bp < 0 ? '−' : '+'}${new Intl.NumberFormat(i18n.lang, { maximumFractionDigits: 2 }).format(Math.abs(bp) / 100)}`
}
export const nameOf = (symbol: string): string => symbol || t('pos.cash')
export const kindName = (kind: string): string => t(`pos.kind.${kind}` as 'pos.kind.cash')
/** Always in months, for a period named beside one in years. */
export const inMonths = (months: number): string => new Intl.NumberFormat(i18n.lang, { style: 'unit', unit: 'month', unitDisplay: 'long' }).format(months)
/** An effect on the whole mix as signed money, no more exact than it is. */
export function effect(bp: number, of: number, currency: string): string {
  const x = Math.abs(bp / 10000) * of
  const step = x >= 10000 ? 1000 : x >= 1000 ? 100 : 10
  const n = Math.round(x / step) * step
  return `${n === 0 ? '' : bp < 0 ? '−' : '+'}${whole(n, currency)}`
}
export function period(months: number): string {
  const years = months >= 12
  return new Intl.NumberFormat(i18n.lang, { style: 'unit', unit: years ? 'year' : 'month', unitDisplay: 'long' }).format(years ? months / 12 : months)
}
