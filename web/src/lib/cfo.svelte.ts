// The virtual CFO: a model reads the whole financial picture the core works
// out and says what matters most and what to do about it. The figures come
// from the app; the model explains them and puts them in order. Briefings
// stay in memory only, never in browser storage.
import { canLookUp, complete, Conversation, loadSettings, type ModelSettings } from './assistant.svelte'
import { CHART_GUIDE, figure, type Figure } from './figure'
import { QUESTIONS_GUIDE } from './markdown'
import { i18n } from './i18n.svelte'
import { app } from './state.svelte'

export interface Action {
  title: string
  why: string
  impact: string
  priority: 'now' | 'soon' | 'later'
  /** A request the person can hand back for the CFO to do it, e.g. update prices. */
  offer?: string
}

export interface Briefing {
  headline: string
  summary: string
  actions: Action[]
  watch: string[]
  questions: string[]
  /** Charts that make the picture clearer, drawn by the app. */
  charts: Figure[]
  /** The model's answer as written, when it was not the JSON asked for. */
  text?: string
}

function language(): string {
  return new Intl.DisplayNames([i18n.lang], { type: 'language' }).of(i18n.lang) ?? i18n.lang
}

/** The picture, as JSON text for the model. */
export function picture(): string {
  return JSON.stringify(app.book?.assistantCall('financial_picture', {}, new Date().toISOString().slice(0, 10)))
}

const ROLE = `You are the person's virtual CFO: a calm, practical finance chief for one household.
The Investor app gives you their whole financial picture. Every figure in it is computed by the app: trust it and never invent numbers.
Weigh things in this order: safety first (an emergency fund, expensive debt), then costs and taxes, then diversification and growth, then long-term goals.
\`signals\` are facts the app found worth acting on, most serious first; use them, but judge for yourself what matters most.
Be specific with their own figures, explain trade-offs, and say when something is a judgement call.
\`upkeep\` lists what may be out of date in their books. When you go through it, ask about one or two things at a time, simplest first, and record each answer once they approve.
You can also do the bookkeeping for them: offer it whenever it helps, and do it once they agree. Plan investments with them: how much, in what, and in which steps; preview the trades, then save it as an investment plan (save_investment) that they can follow and change, and that shows on the app's Plan an investment screen. When they place one of its trades, record it with record_trade and the plan's investment and step ids so it is ticked off; offer to mark the plan done when every trade is placed, and to update it when things change. Record money moving between their accounts, a currency exchange or a transfer fee; record a trade once they have placed it. Every change waits for their approval in the app.
{prices}
For questions about their books (an entry, where it came from, an account's history or balance), look it up with the journal and accounts tools and cite entries by id. Explain in plain words what the entry means for their money. When something is filed wrongly (a bank fee booked as money taken out, the wrong bank account), say so and offer to correct it with reclassify_entry; to record something missing, use move_money or the other tools.
You are not a licensed adviser: do not name specific securities to buy; talk in principles (for example a low-cost, broadly diversified fund) and what to check.`

const LOOK_UP = `Keep prices and exchange rates current: when \`stale_prices\` or \`upkeep\` shows old ones, offer to look them up and update them yourself, and do it when they ask (update_prices, with each page's address). Mention any figure that moved more than 20%: it may be another listing or currency.`
const ASK = `Keep prices and exchange rates current: when \`stale_prices\` or \`upkeep\` shows old ones, offer to update them with the prices and rates they read at their broker (you cannot look them up yourself).`

/** The role, with what this model can do about prices. */
function role(): string {
  return ROLE.replace('{prices}', canLookUp(loadSettings()) ? LOOK_UP : ASK)
}

/** The CFO's role and the picture, for the system prompt of a conversation. */
export function persona(): string {
  return `${role()}\n\n${QUESTIONS_GUIDE}\n\n${CHART_GUIDE}\nTo draw one in an answer, put its JSON alone in a fenced block: \`\`\`chart, then the JSON, then \`\`\`.\n\nTheir financial picture now (the financial_picture tool's result):\n${picture()}`
}

const FORMAT = `Write a short briefing. Reply with JSON only, no other text, in this shape:
{"headline": "one sentence on where they stand",
 "summary": "two or three sentences",
 "actions": [{"title": "what to do, as an instruction", "why": "the reason, with their figures", "impact": "what it is worth or changes", "priority": "now" | "soon" | "later", "offer": "only when you can do it for them in the app (update prices and rates, plan an investment, plan or record a trade, move money): their request to you in their own words, e.g. 'Update the prices of VUAA and VWCE'"}],
 "watch": ["a risk to keep an eye on"],
 "questions": ["a question worth asking themselves"],
 "charts": [a chart, as described below]}
Three to five actions, most important first; at most three items in watch and in questions.
Add one to three charts that show where they stand at a glance, for example where their money is, debts against what they own, or the plan against what they did.

${CHART_GUIDE}`

/** Reads the briefing out of the model's answer, which may be wrapped in a code fence or text. */
export function parse(text: string): Briefing {
  const start = text.indexOf('{')
  const end = text.lastIndexOf('}')
  try {
    const data = JSON.parse(text.slice(start, end + 1)) as Partial<Briefing>
    if (typeof data.headline !== 'string' || !Array.isArray(data.actions)) throw new Error('not a briefing')
    const priorities = ['now', 'soon', 'later']
    return {
      headline: data.headline,
      summary: String(data.summary ?? ''),
      actions: data.actions
        .filter((a) => a && typeof a.title === 'string')
        .map((a) => ({ title: a.title, why: String(a.why ?? ''), impact: String(a.impact ?? ''), priority: priorities.includes(a.priority) ? a.priority : 'soon', ...(typeof a.offer === 'string' && a.offer.trim() ? { offer: a.offer.trim() } : {}) })),
      watch: (data.watch ?? []).map(String),
      questions: (data.questions ?? []).map(String),
      charts: (Array.isArray(data.charts) ? data.charts : []).map(figure).filter((f): f is Figure => f !== null).slice(0, 3),
    }
  } catch {
    return { headline: '', summary: '', actions: [], watch: [], questions: [], charts: [], text: text.trim() }
  }
}

class Cfo {
  briefing = $state<Briefing | null>(null)
  at = $state<Date | null>(null)
  busy = $state(false)
  error = $state('')
  conversation = $state<Conversation | null>(null)

  get settings(): ModelSettings | null {
    return loadSettings()
  }

  async brief(): Promise<void> {
    const settings = this.settings
    if (!settings || this.busy) return
    this.busy = true
    this.error = ''
    try {
      const system = `${role()}\n\nAnswer in ${language()}.`
      const text = await complete(settings, system, `${FORMAT}\n\nTheir financial picture:\n${picture()}`)
      this.briefing = parse(text)
      this.at = new Date()
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e)
    } finally {
      this.busy = false
    }
  }

  /** Asks the CFO a question, starting a conversation if there is none. */
  async ask(text: string): Promise<void> {
    const settings = this.settings
    if (!settings) return
    this.conversation ??= new Conversation(settings, persona)
    await this.conversation.send(text)
  }

  /** What may be out of date in the books, as the core lists it. */
  upkeep(): unknown[] {
    try {
      return (JSON.parse(picture()) as { upkeep?: unknown[] }).upkeep ?? []
    } catch {
      return []
    }
  }

  private checked = new WeakSet<object>()

  /** Once per opened file: when something may be out of date, the CFO goes
   * through it with the person, a question at a time. Returns whether it started. */
  checkIn(request: string): boolean {
    const book = app.book
    if (!book || app.example || !this.settings || this.checked.has(book)) return false
    this.checked.add(book)
    if (!this.upkeep().length || this.conversation?.bubbles.length) return false
    void this.ask(request)
    return true
  }

  /** Forgets the briefing and conversation, e.g. when the file is locked. */
  reset(): void {
    this.briefing = null
    this.at = null
    this.conversation = null
    this.error = ''
  }
}

export const cfo = new Cfo()
