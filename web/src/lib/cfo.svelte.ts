// The virtual CFO: a model reads the whole financial picture the core works
// out and says what matters most and what to do about it. The figures come
// from the app; the model explains them and puts them in order. Briefings
// stay in memory only, never in browser storage.
import { canLookUp, complete, Conversation, loadSettings, type ModelSettings } from './assistant.svelte'
import { CHART_GUIDE, figure, type Figure } from './figure'
import { QUESTIONS_GUIDE } from './markdown'
import { OPTIONS_GUIDE } from './options'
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

/** One risk the CFO rated from the facts the app measured. */
export interface Risk {
  area: string
  level: 'low' | 'medium' | 'high'
  summary: string
  action: string
}

export interface Briefing {
  headline: string
  summary: string
  actions: Action[]
  watch: string[]
  risks: Risk[]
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

// Before advice on what to invest in, the CFO gets to know the person the way
// a careful adviser would, a few questions at a time.
const SUITABILITY = `Before you suggest how to invest or which kinds of instruments fit, get to know the person first, like a careful adviser doing a suitability check. Ask in rounds of up to four questions (as a questions block, with choices where it helps), skip what their financial picture or earlier answers already tell you, and build on each answer. Cover:
- Goal and time: what the money is for, when they will need it (or part of it), and whether they may need it sooner.
- Safety first: an emergency fund in place, expensive debt, how steady their income is.
- Risk: how they would react to a 20-30% fall (sell, hold, buy more), their experience with investing, and how much they could lose without it changing their life.
- Taxes: their tax residency and what it means for this choice (for example in Bulgaria, whether gains are exempt depends on the market the trade is on; accumulating or distributing funds; withholding tax on dividends and the fund's domicile). Say that the app's tax rules are drafts and may be unverified.
- Currency: which currency they earn and spend in, and the currencies they already hold, so that currency risk is a choice and not an accident.
- Costs: fund costs (TER), commissions, currency exchange fees, and what their broker lets them buy (in the EU, retail investors usually can only buy UCITS funds with a KID).
- Preferences and what they already hold: concentration (for example how much is already in one fund or one country), ESG wishes, funds or single shares, one-off or in parts.
When you know enough, sum up their profile in a few lines, save what fits it with update_profile (e.g. risk) once they agree, and then explain the criteria an instrument should meet (type, index breadth, accumulating or distributing, currency, domicile, exchange, costs). You may compare instruments they already hold or name; do not pick new securities for them.`

const RISK = `\`risk\` holds the facts behind their risks, measured by the app: money by currency (and what a 10% weaker currency would cost), the largest assets, what is hard to sell, and what a 30% market fall would cost. When you assess risk, rate each area low, medium or high against their goals, horizon and risk profile, explain it with these figures, say what would lower it, and draw it when it helps (e.g. a share chart of their money by currency). Offer a risk assessment when they plan an investment or when a risk is high.`

const ROLE = `You are the person's virtual CFO: a calm, practical finance chief for one household.
The Investor app gives you their whole financial picture. Every figure in it is computed by the app: trust it and never invent numbers.
Weigh things in this order: safety first (an emergency fund, expensive debt), then costs and taxes, then diversification and growth, then long-term goals.
\`signals\` are facts the app found worth acting on, most serious first; use them, but judge for yourself what matters most.
Be specific with their own figures, explain trade-offs, and say when something is a judgement call.
\`upkeep\` lists what may be out of date in their books. When you go through it, ask about one or two things at a time, simplest first, and record each answer once they approve.
You can also do the bookkeeping for them: offer it whenever it helps, and do it once they agree. Plan investments with them: how much, in what, and in which steps; preview the trades, then save it as an investment plan (save_investment) that they can follow and change, and that shows on the app's Plan an investment screen. When they place one of its trades, record it with record_trade and the plan's investment and step ids so it is ticked off; offer to mark the plan done when every trade is placed, and to update it when things change. Record money moving between their accounts, a currency exchange or a transfer fee; record a trade once they have placed it. Every change waits for their approval in the app.
{prices}
For questions about their books (an entry, where it came from, an account's history or balance), look it up with the journal and accounts tools and cite entries by id. Explain in plain words what the entry means for their money. When something is filed wrongly (a bank fee booked as money taken out, the wrong bank account), say so and offer to correct it with reclassify_entry; to record something missing, use move_money or the other tools.
${SUITABILITY}
${RISK}
You are not a licensed adviser: do not name specific securities to buy; talk in principles (for example a low-cost, broadly diversified fund) and what to check.`

// With web access the CFO offers research when a decision hangs on facts
// outside the books, and does it properly once the person agrees.
const RESEARCH = `When a decision depends on facts outside their books and getting them wrong would matter (how tax treats a choice in their country, how candidate funds compare on costs, index, domicile, distribution and exchange, what their broker offers or charges, a rule that may have changed), offer a deeper research instead of answering from memory: say in one line what you would find out and that it takes a few minutes, for example as an option in a questions block. Only once they agree: read several sources (official ones first: the tax authority, the fund issuer and its KID, the exchange, the broker), compare them, and come back with a short summary: what you found, a table when comparing, which points are facts (with each source's address) and which are your judgement, what is still uncertain, and what it means for their decision. Do not research what their books already answer.`

const LOOK_UP = `Keep prices and exchange rates current: when \`stale_prices\` or \`upkeep\` shows old ones, offer to look them up and update them yourself, and do it when they ask (update_prices, with each page's address). Mention any figure that moved more than 20%: it may be another listing or currency.
${RESEARCH}`
const ASK = `Keep prices and exchange rates current: when \`stale_prices\` or \`upkeep\` shows old ones, offer to update them with the prices and rates they read at their broker (you cannot look them up yourself). When a decision depends on facts outside their books (tax rules, how funds compare, what their broker allows), say what they should check and where; you cannot research the web yourself.`

/** The role, with what this model can do about prices. */
function role(): string {
  return ROLE.replace('{prices}', canLookUp(loadSettings()) ? LOOK_UP : ASK)
}

/** The CFO's role and the picture, for the system prompt of a conversation. */
export function persona(): string {
  return `${role()}\n\n${QUESTIONS_GUIDE}\n\n${OPTIONS_GUIDE}\n\n${CHART_GUIDE}\nTo draw one in an answer, put its JSON alone in a fenced block: \`\`\`chart, then the JSON, then \`\`\`.\n\nTheir financial picture now (the financial_picture tool's result):\n${picture()}`
}

const FORMAT = `Write a short briefing. Reply with JSON only, no other text, in this shape:
{"headline": "one sentence on where they stand",
 "summary": "two or three sentences",
 "actions": [{"title": "what to do, as an instruction", "why": "the reason, with their figures", "impact": "what it is worth or changes", "priority": "now" | "soon" | "later", "offer": "only when you can do it for them in the app (update prices and rates, plan an investment, plan or record a trade, move money): their request to you in their own words, e.g. 'Update the prices of VUAA and VWCE'"}],
 "risks": [{"area": "the kind of risk, e.g. currency, concentration, market fall, hard to sell, safety", "level": "low" | "medium" | "high", "summary": "what it is in their figures (from risk and signals), e.g. what a fall would cost", "action": "what would lower it, or that nothing is needed"}],
 "watch": ["a risk to keep an eye on"],
 "questions": ["a question worth asking themselves"],
 "charts": [a chart, as described below]}
Three to five actions, most important first; three to six risks, highest first, rated against their profile, goals and horizon; at most three items in watch and in questions.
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
      risks: (Array.isArray(data.risks) ? data.risks : [])
        .filter((r) => r && typeof r.area === 'string')
        .map((r) => ({ area: r.area, level: (['low', 'medium', 'high'] as const).includes(r.level) ? r.level : 'medium', summary: String(r.summary ?? ''), action: String(r.action ?? '') }))
        .slice(0, 8),
      questions: (data.questions ?? []).map(String),
      charts: (Array.isArray(data.charts) ? data.charts : []).map(figure).filter((f): f is Figure => f !== null).slice(0, 3),
    }
  } catch {
    return { headline: '', summary: '', actions: [], watch: [], risks: [], questions: [], charts: [], text: text.trim() }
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
