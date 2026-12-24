import { readFileSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import init, { Session } from '../src/lib/core-wasm/core.js'

// Claude's outlook, simulations and the prediction log, with a stand-in
// Claude that answers from what it was sent. All figures are invented.

type Asked = { id?: string; system: string; prompt: string; web: boolean }
type Stand = { asked: Asked[]; log: string | null; refuse: number; hang: boolean; failLog: boolean; badScenarios?: boolean; stopped: string[] }
declare global {
  interface Window {
    __stand: Stand
  }
}

const day = (days: number) => new Date(Date.now() + days * 864e5).toISOString().slice(0, 10)

/** Runs in the page: the desktop app's commands, with an invented Claude. */
function standIn(options: { bytes: number[] | null; days: string[] }): void {
  localStorage.setItem('investor.assistant-model', JSON.stringify({ kind: 'claude_code', url: '', model: 'Claude Code', apiKey: '' }))
  const stand: Stand = { asked: [], log: null, refuse: 0, hang: false, failLog: false, stopped: [] }
  window.__stand = stand
  const [soon, later] = options.days
  const view = { question: 'Will it be higher?', start: 74, start_why: 'Years that rose since 1972', years: 54, adjustments: [{ why: 'Rates are rising', points: -6, findings: ['f1'] }] }
  function answer(a: Asked): unknown {
    if (a.prompt.includes('"candidates": [{')) {
      return {
        findings: [
          { id: 'f1', text: 'The central bank decides on rates.', url: 'https://example.org/calendar', symbols: ['AGGH'], date: soon },
          { id: 'f2', text: 'World shares rose in 74% of years.', url: 'https://example.org/history', symbols: ['VWCE'] },
          { id: 'f3', text: 'A date without a page.', url: '', date: soon },
        ],
        costs: [{ symbol: 'VWCE', percent: 0.19, finding: 'f2' }],
        candidates: [{ symbol: 'XEON', name: 'Overnight rate fund', kind: 'short_bonds', finding: 'f2' }],
      }
    }
    if (a.prompt.includes('"verdict": "…"')) {
      const known = JSON.parse(/\("" is cash at a broker\): (\{.*\})\n/.exec(a.prompt)![1]) as { holdings: { symbol: string; share: number }[] }
      const other = (s: string) => [{ symbol: s === 'VWCE' ? 'AGGH' : 'VWCE', why: 'They do not move together.' }]
      const cash = known.holdings.find((h) => h.symbol === '')!.share
      const moved = Math.floor(cash / 2)
      const row = (symbol: string, share: number) => ({ symbol, share, why: `Reason for ${symbol || 'cash'}.`, with_others: other(symbol), ...(symbol ? { short: view, long: { ...view, start: 93 } } : {}) })
      const prediction = (i: number) => ({ question: `Will the central bank rate be above ${i}%?`, settles: later, rule: 'Its key rates page shows more.', start: 60, years: 26, adjustments: [{ why: 'Prices expect it', points: 5, findings: ['f1'] }], against: ['A higher number.'], change_mind: 'Lower inflation.', symbols: ['AGGH'] })
      return {
        verdict: 'Hold most of it and put spare cash to work.',
        reason: 'Time is on your side.',
        ahead: { short: { title: 'A bumpy year.', text: 'Rates decide most of it.' }, long: { title: 'Time helps you.', text: 'Staying invested matters most.' } },
        changes: [{ direction: 'worse', text: 'Rates may rise again.' }],
        drivers: [
          { title: 'Rates stay high', why: 'Bonds pay more.', act: 'Keep buying bonds.', from_year: 1, to_year: 3, findings: ['f1'], outcomes: [{ text: 'Stay high', chance: 50, effects: [{ symbol: 'VWCE', direction: 'hurts', size: 'small' }] }, { text: 'Come down', chance: 50, effects: [{ symbol: 'VWCE', direction: 'helps', size: 'small' }] }] },
          { title: 'A deep fall in shares', why: 'Common over the years.', act: 'Do not sell.', from_year: 0, to_year: 3, outcomes: [{ text: 'Happens', chance: 60, effects: [{ symbol: 'VWCE', direction: 'hurts', size: 'large' }] }, { text: 'Does not', chance: 40, effects: [] }] },
        ],
        parts: 3,
        suggestions: [...known.holdings.map((h) => row(h.symbol, h.symbol ? h.share : Math.round((h.share - moved) * 100) / 100)), row('XEON', moved)],
        dates: [
          { finding: 'f1', what: 'Rate decision', why: 'Bonds follow it.', act: 'Nothing on the day.', outcomes: [{ text: 'Rates rise', chance: 80, effects: [{ symbol: 'AGGH', direction: 'hurts', size: 'medium' }] }, { text: 'No change', chance: 20, effects: [] }] },
          { finding: 'f3', what: 'A date nobody can check', outcomes: [{ text: 'Yes', chance: 50, effects: [] }, { text: 'No', chance: 50, effects: [] }] },
        ].slice(0, 1),
        predictions: [1, 2, 3, 4, 5].map(prediction),
        notes: [{ kind: 'warning', title: 'Cash loses to inflation', text: 'It earns nothing.', symbols: [''], findings: [] }, { kind: 'idea', title: 'Overnight fund', text: 'It earns interest.', symbols: ['XEON'], findings: ['f2'] }],
        bank_idea: { symbol: 'XEON', percent: 20, why: 'It pays interest and is easy to sell.' },
      }
    }
    if (a.prompt.includes('"periods": [{')) {
      const years = Number(/12 months, until [^;]*; (\d+) months/.exec(a.prompt)![1])
      const event = (text: string, chance: number, x: number) => ({ text, date: soon, chance, shift_yes: [-x, 0, x, x, 0, 0], shift_no: [0.2, 0, -0.2, -0.2, 0, 0] })
      const period = (months: number, name: string) => ({
        months,
        events: [event('Rates rise', 60, 0.5), event('Shares fall deeply', 15, 2)],
        scenarios: [
          { name: `${name} crisis`, set: ['either', 'yes'], chance: 15, summary: 'Shares lose the most.' },
          { name: `${name} as expected`, set: ['yes', 'no'], chance: 50, summary: 'Rates rise a little.' },
          { name: `${name} calm`, set: ['no', 'no'], chance: 25, summary: 'Rates stay.' },
        ],
      })
      if (stand.badScenarios) return { periods: [] }
      return { periods: [period(12, 'Year'), period(years, 'Long')] }
    }
    if (a.prompt.includes('"simulations": [{')) {
      const known = JSON.parse(/total in percent: (\{.*\})\n/.exec(a.prompt)![1]) as { holdings: { symbol: string; share: number }[] }
      const shares = Object.fromEntries(known.holdings.map((h) => [h.symbol, h.share]))
      const force = (x: number) => [0, 0, x, 0, 0, 0]
      return { simulations: [{ name: 'Rates rise', shares, months: 12, parts: 1, commission: 2, gap: 0.1, conditions: [{ text: 'Rates rise', date: soon, chance: 80, set: 'yes', shift_yes: force(0.6), shift_no: force(-0.3) }], joint: 80, summary: 'Keeps the mix while rates rise.' }] }
    }
    if (a.prompt.includes('"summaries"')) {
      const ids = [...a.prompt.split('Their simulations')[1].matchAll(/"id":"([^"]+)"/g)].map((m) => m[1])
      return { summaries: ids.map((id) => ({ id, text: `Summary of ${id}.` })), pick: { id: ids[0], why: 'It costs least.' } }
    }
    if (a.prompt.includes('"changes": [{')) return { changes: [{ text: 'Trust market odds a little less.', why: 'Three were too high.', entries: ['p-20260101-000000-07', 'unknown'] }] }
    if (a.prompt.includes('"look_up"')) return { answer: 'It has long bonds in it.', look_up: 'average maturity of global government bond funds' }
    return { answer: 'About eight years.', url: 'https://example.org/maturity' }
  }
  ;(window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
    invoke: async (cmd: string, args: never) => {
      const a = args as Asked & { lines: string[]; id: string }
      switch (cmd) {
        case 'bridge_next':
          return await new Promise((r) => setTimeout(() => r(null), 2000))
        case 'claude_code_path':
          return '/Users/me/.local/bin/claude'
        case 'claude_code_model':
          return 'claude-test'
        case 'model_request':
          return { status: 404, body: '' }
        case 'launch_file':
          return options.bytes ? { path: '/tmp/family.invest', name: 'family.invest' } : null
        case 'read_invest':
          return new Uint8Array(options.bytes!).buffer
        case 'modified_invest':
          return 1
        case 'append_log':
          if (stand.failLog) throw 'the disk is full'
          stand.log = (stand.log ?? '') + a.lines.map((l) => `${l}\n`).join('')
          return null
        case 'read_log':
          return stand.log
        case 'delete_log':
          stand.log = null
          return null
        case 'claude_code_cancel':
          stand.stopped.push(a.id)
          return null
        case 'claude_code_ask':
          stand.asked.push(a)
          if (stand.hang) return await new Promise(() => {})
          if (stand.refuse > 0 && !a.web) {
            stand.refuse--
            return '{"verdict": "No suggestions"}'
          }
          return JSON.stringify(answer(a))
      }
      return null
    },
  }
}

const desktop = (page: Page, bytes: number[] | null = null) => page.addInitScript(standIn, { bytes, days: [day(40), day(80)] })
const stand = (page: Page) => page.evaluate(() => window.__stand)
const tab = (page: Page, name: string) => page.getByRole('tab', { name, exact: true }).click()

async function outlook(page: Page, scenarios = true): Promise<void> {
  await page.getByRole('button', { name: 'Agree and ask Claude' }).click()
  await expect(page.getByRole('heading', { name: 'Hold most of it and put spare cash to work.' })).toBeVisible()
  if (scenarios) await expect(page.getByText('Something else happens')).toBeVisible()
}

/** Opens a real file as the desktop app does, so there is a place for a log. */
async function ownFile(page: Page): Promise<void> {
  await init({ module_or_path: readFileSync(new URL('../src/lib/core-wasm/core_bg.wasm', import.meta.url)) })
  await desktop(page, [...Session.example(day(0), 'en').seal()])
  await page.goto('/app/')
  await page.getByLabel('Password', { exact: true }).fill('example')
  await page.keyboard.press('Enter')
  await page.locator('aside nav').getByRole('button', { name: 'Positioning' }).click()
}

test('an outlook asks first, sends no amounts, judges everything and becomes a plan', async ({ page }) => {
  await desktop(page)
  await page.goto('/app/#example/positioning')
  await expect(page.getByRole('heading', { name: 'What Claude is sent' })).toBeVisible()
  expect((await stand(page)).asked).toHaveLength(0)
  await page.getByRole('radio', { name: '20 years' }).check()
  await outlook(page)

  const asked = (await stand(page)).asked
  expect(asked.slice(0, 2).map((a) => a.web)).toEqual([true, false])
  expect(asked[0].prompt).not.toContain('"share"')
  expect(asked[1].prompt).toContain('in 20 years')
  for (const a of asked) expect(a.system + a.prompt).not.toMatch(/€|EUR \d|IBKR|Revolut/)

  // The amounts beside the shares are the app's own.
  const row = page.getByRole('row', { name: /^XEON/ })
  await expect(row).toContainText('Not held yet')
  await expect(row).toContainText('€')
  // Money at the bank is named apart, with one idea for part of it.
  await expect(page.getByText(/^Money in bank accounts is a reserve/)).toContainText('€')
  await expect(page.getByText(/^An idea for about 20% of it/)).toContainText('XEON')
  await page.getByRole('button', { name: 'Why: VWCE' }).click()
  await expect(page.getByRole('heading', { name: 'VWCE: Hold' })).toBeVisible()
  await expect(page.getByText('Rates are rising').first()).toBeVisible()
  await page.getByRole('button', { name: 'Add the changes to my plan' }).click()
  await expect(page.getByText('Added to your plan: XEON. Nothing is ordered.')).toBeVisible()

  await tab(page, 'Track record')
  await page.getByRole('button', { name: /above 3%/ }).click()
  await expect(page.getByText('Lower inflation.')).toBeVisible()
})

test('each period shows its own chart and points, and new money has a place to go', async ({ page }) => {
  await desktop(page)
  await page.goto('/app/#example/positioning')
  await page.getByRole('radio', { name: '10 years' }).check()
  await outlook(page)
  const ahead = page.getByRole('region', { name: 'How your money could look' })
  await expect(ahead).toContainText('A bumpy year.')
  await expect(ahead.getByRole('listitem')).toHaveCount(1)
  await expect(ahead.getByRole('listitem')).toContainText('Nothing on the day.')
  await expect(ahead.getByRole('listitem')).toContainText(/Rates rise\s*−€/)
  await expect(ahead).not.toContainText('A date without a page.')
  await ahead.getByText('What it does to each holding').click()
  await expect(ahead.getByText('hurts, somewhat')).toBeVisible()
  await expect(page.getByText('Since the outlook of')).toHaveCount(0)

  await ahead.getByRole('button', { name: '10 years' }).click()
  await expect(ahead).toContainText('Time helps you.')
  await expect(ahead.getByRole('listitem')).toHaveCount(2)
  await ahead.getByRole('button', { name: /^\d\. A deep fall/ }).click()
  await expect(ahead.getByRole('button', { name: /^\d\. A deep fall/ })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByRole('heading', { name: 'What you hold, over 10 years' })).toBeVisible()

  // The amount is typed here, stays here, and moves both the chart and the plan.
  const next = page.getByRole('region', { name: 'Your next investment' })
  const middle = ahead.locator('.end strong').nth(1)
  await next.getByLabel('I add each month').fill('250')
  await page.keyboard.press('Tab')
  await expect(next.getByText(/: put €250 into XEON\.$/)).toBeVisible()
  await expect(next.getByRole('listitem')).toHaveCount(6)
  const counted = (await middle.textContent())!
  await ahead.getByRole('checkbox', { name: /€250/ }).uncheck()
  await expect(middle).not.toHaveText(counted)
  await next.getByRole('button', { name: 'Add this to my plan' }).click()
  await expect(next.getByText('Added to your plan: XEON. Nothing is ordered.')).toBeVisible()

  await page.getByRole('button', { name: 'Ask for a new outlook' }).click()
  await page.getByRole('button', { name: 'Ask Claude', exact: true }).click()
  await expect(page.getByText('Rates may rise again.')).toBeVisible()
  const last = (await stand(page)).asked.at(-1)!
  expect(last.prompt).toContain('"adds_money_monthly":true')
  expect(last.prompt).not.toMatch(/\b250\b/)
})

test('a refused answer is tried once more, and stopping keeps the outlook', async ({ page }) => {
  await desktop(page)
  await page.goto('/app/#example/positioning')
  await page.evaluate(() => (window.__stand.refuse = 1))
  await outlook(page)
  let s = await stand(page)
  expect(s.asked).toHaveLength(4)
  expect(s.asked[2].prompt).toContain('Your last answer was refused')

  const again = async () => {
    await page.getByRole('button', { name: 'Ask for a new outlook' }).click()
    await page.getByRole('button', { name: 'Ask Claude', exact: true }).click()
  }
  await page.evaluate(() => (window.__stand.refuse = 2))
  await again()
  await expect(page.getByRole('alert')).toContainText('Claude did not finish.')
  await page.getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByRole('heading', { name: /^Hold most of it/ })).toBeVisible()

  await page.evaluate(() => (window.__stand.hang = true))
  await again()
  await page.getByRole('button', { name: 'Stop' }).click()
  s = await stand(page)
  expect(s.stopped).toEqual([s.asked.at(-1)!.id])
  await page.getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByRole('heading', { name: /^Hold most of it/ })).toBeVisible()
})

test('a new outlook can be asked for from any tab, and Claude Code set up from here', async ({ page }) => {
  await desktop(page)
  await page.goto('/app/#example/positioning')
  await outlook(page)
  for (const name of ['Simulations', 'Track record', 'Conditions', 'Outlook']) {
    await tab(page, name)
    await expect(page.getByRole('button', { name: 'Ask for a new outlook' })).toBeVisible()
  }
  await tab(page, 'Conditions')
  await page.getByRole('button', { name: 'Ask for a new outlook' }).click()
  await page.getByRole('radio', { name: '3 years' }).check()
  await page.getByRole('button', { name: 'Ask Claude', exact: true }).click()
  await expect(page.getByText(/for money needed in 3 years/)).toBeVisible()
  await expect.poll(async () => (await stand(page)).asked.length).toBe(6)

  // Without Claude Code the page leads to its setup, and follows it.
  await page.getByRole('button', { name: 'Assistant' }).first().click()
  await page.getByRole('button', { name: 'Model settings' }).click()
  await page.getByRole('button', { name: 'Forget this model' }).click()
  await page.getByRole('button', { name: 'Set up Claude Code' }).click()
  await expect(page.getByRole('radio', { name: /^Claude Code/ })).toHaveAttribute('aria-checked', 'true')
  await page.locator('#assistant').getByRole('button', { name: 'Start', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Ask for a new outlook' })).toBeVisible()
})

test('a question about a holding; a web lookup only after a yes', async ({ page }) => {
  await desktop(page)
  await page.goto('/app/#example/positioning')
  await outlook(page)
  await page.getByRole('button', { name: 'Why: AGGH' }).click()
  await page.getByRole('button', { name: 'Ask about AGGH' }).click()
  await page.getByLabel('Your question').fill('Why does it fall when rates rise?')
  await page.keyboard.press('Enter')
  await expect(page.getByText('It has long bonds in it.')).toBeVisible()
  await expect(page.getByText('average maturity of global government bond funds')).toBeVisible()
  expect((await stand(page)).asked.filter((a) => a.web)).toHaveLength(1)
  await page.getByRole('button', { name: 'Look it up' }).click()
  await expect(page.getByText('About eight years.')).toBeVisible()
  const last = (await stand(page)).asked.at(-1)!
  expect(last.web).toBe(true)
  expect(last.prompt).not.toContain('AGGH')
})

test('every outlook brings scenarios with a likelihood, most likely first, to open and change', async ({ page }) => {
  await desktop(page)
  await page.goto('/app/#example/positioning')
  await page.evaluate(() => (window.__stand.badScenarios = true))
  await outlook(page, false)
  // The outlook stays when only the scenarios fail, and they can be asked for alone.
  await expect(page.getByText('Claude did not finish the scenarios. Your outlook is kept.')).toBeVisible()
  await page.evaluate(() => (window.__stand.badScenarios = false))
  await page.getByRole('button', { name: 'Build scenarios' }).click()
  const card = page.getByRole('region', { name: 'How it could go: 12 months' })
  const rows = card.locator('tbody tr')
  await expect(rows).toHaveCount(4)
  await expect(rows.nth(0)).toContainText('Year as expected')
  await expect(rows.nth(0)).toContainText('50% Likely')
  await expect(rows.nth(1)).toContainText('25% Possible')
  await expect(rows.nth(2)).toContainText('15% Unlikely')
  await expect(rows.nth(2)).toContainText('Happens: Shares fall deeply')
  await expect(rows.nth(3)).toContainText('Something else happens')
  await expect(rows.nth(3)).toContainText('10%')
  expect((await stand(page)).asked.at(-1)!.web).toBe(false)

  // Stopped while they are built again: the ones there are stay.
  await page.evaluate(() => (window.__stand.hang = true))
  await page.getByRole('button', { name: 'Build them again' }).click()
  await expect(page.getByRole('heading', { name: 'Step 3 of 3: building scenarios' })).toBeVisible()
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(rows).toHaveCount(4)

  await card.getByRole('button', { name: 'Open Year crisis' }).click()
  await expect(page.getByRole('tab', { name: 'Year crisis' })).toHaveAttribute('aria-selected', 'true')
  await expect(page.getByRole('tab', { name: 'Long calm' })).toBeVisible()
  await expect(page.getByText('Chance of these events: 15%.')).toBeVisible()
})

test('simulations by hand work on the website and can be compared', async ({ page }) => {
  await page.goto('/app/#example/positioning')
  await expect(page.getByText(/Simulations by hand work without it/)).toBeVisible()
  await tab(page, 'Simulations')
  await page.getByRole('button', { name: 'Start from my portfolio' }).click()
  await expect(page.getByText('This is your portfolio as it is.')).toBeVisible()
  await page.getByRole('spinbutton', { name: 'VWCE, percent' }).fill('5')
  await page.keyboard.press('Tab')
  await expect(page.getByText(/^Middle result against changing nothing/)).toBeVisible()
  const total = page.locator('.costs .total td')
  const before = await total.textContent()
  await page.getByLabel(/^Per order/).fill('50')
  await page.keyboard.press('Tab')
  await expect(total).not.toHaveText(before!)
  const money = async (l: string) => Number((await page.locator('.costs').getByRole('row', { name: l }).locator('td').textContent())!.replace(/[^\d.]/g, ''))
  const parts = (await money('Order fees')) + (await money('Price gap')) + (await money('Fund costs')) + (await money('Tax on sales'))
  expect(parts).toBeCloseTo(await money('Total'), 1)

  await page.getByRole('button', { name: 'Copy', exact: true }).click()
  await page.getByLabel('Period').selectOption('120')
  await expect(page.getByRole('tab', { name: 'Copy of Simulation 1' })).toHaveAttribute('aria-selected', 'true')
  await expect(page.getByRole('heading', { name: 'Side by side' })).toBeVisible()
  await expect(page.getByRole('row', { name: /^Copy of Simulation 1/ })).toContainText('10 years')
  // Changes stay when another tab is opened.
  await page.getByRole('tab', { name: 'Simulation 1', exact: true }).click()
  await expect(page.getByLabel(/^Per order/)).toHaveValue('50')
})

test('Claude sets up a simulation with the same controls, sums them up and picks one', async ({ page }) => {
  await desktop(page)
  await page.goto('/app/#example/positioning')
  await outlook(page)
  await page.getByRole('button', { name: 'Open as a simulation' }).click()
  await expect(page.getByRole('tab', { name: "Claude's suggestion" })).toHaveAttribute('aria-selected', 'true')
  await tab(page, '+ New simulation')
  await page.getByLabel('What would you like to try?').fill('What if rates rise?')
  await page.getByRole('button', { name: 'Set it up' }).click()
  await expect(page.getByText('Keeps the mix while rates rise.')).toBeVisible()
  await expect(page.getByText('Chance of these events: 80%.')).toBeVisible()
  await page.getByRole('button', { name: 'Ask Claude which one it would pick' }).click()
  await expect(page.getByText(/^Claude would pick/)).toBeVisible()
  await expect(page.getByText(/^Summary of /)).toBeVisible()
  await page.getByRole('radio', { name: 'Does not' }).check()
  await expect(page.getByText('Chance of these events: 20%.')).toBeVisible()
  await expect(page.getByText('Written before your changes')).toBeVisible()
  await expect(page.getByText('The simulations have changed since')).toBeVisible()
})

test('ten years of fifteen holdings are worked out within a second', async ({ page }) => {
  await page.goto('/app/#example/positioning')
  await tab(page, 'Simulations')
  await page.getByRole('button', { name: 'Start from my portfolio' }).click()
  await page.getByText('Add something you do not hold').click()
  const held = await page.locator('.share').count()
  for (let i = 0; i < 16 - held; i++) {
    await page.getByLabel('Ticker').fill(`T${i}`)
    await page.getByRole('button', { name: 'Add', exact: true }).click()
    const box = page.getByRole('spinbutton', { name: `T${i}, percent` })
    await box.fill('1')
    await box.blur()
  }
  await expect(page.locator('.share')).toHaveCount(16)
  const middle = page.locator('.ends .big')
  const before = await middle.textContent()
  await page.evaluate(() => {
    const w = window as unknown as { __took: number }
    const target = document.querySelector('.ends .big')!
    const select = [...document.querySelectorAll('select')].find((s) => [...s.options].some((o) => o.text === '10 years'))!
    const from = performance.now()
    new MutationObserver(() => (w.__took ??= performance.now() - from)).observe(target, { childList: true, characterData: true, subtree: true })
    select.selectedIndex = 3
    select.dispatchEvent(new Event('change', { bubbles: true }))
  })
  await expect(middle).not.toHaveText(before!)
  const took = await page.evaluate(() => (window as unknown as { __took: number }).__took)
  console.log(`10 years, 15 holdings: ${Math.round(took)} ms`)
  expect(took).toBeLessThan(1000)
})

test('the log is off until switched on, leaves out amounts, and survives a failed write', async ({ page }) => {
  await ownFile(page)
  await outlook(page)
  expect((await stand(page)).log).toBeNull()
  await tab(page, 'Track record')
  await page.getByRole('button', { name: 'Open settings' }).click()
  await page.getByRole('checkbox', { name: /^Keep a prediction log/ }).check()
  await expect(page.getByText('The log is plain text, not encrypted.')).toBeVisible()
  await page.locator('aside nav').getByRole('button', { name: 'Positioning' }).click()
  const again = async () => {
    await tab(page, 'Outlook')
    await page.getByRole('button', { name: 'Ask for a new outlook' }).click()
    await page.getByRole('button', { name: 'Ask Claude', exact: true }).click()
    await expect(page.getByRole('heading', { name: /^Hold most of it/ })).toBeVisible()
  }
  await again()
  await tab(page, 'Track record')
  await expect(page.getByText('Too early to say how good the predictions are')).toBeVisible()
  const log = (await stand(page)).log!
  const lines = log.trim().split('\n').map((l) => JSON.parse(l) as Record<string, unknown>)
  expect(lines.filter((l) => l.kind === 'prediction' && !l.suggestion)).toHaveLength(5)
  expect(log).toContain('claude-test')
  expect(log).not.toMatch(/€|"amount|IBKR|Revolut/)

  await page.evaluate(() => (window.__stand.failLog = true))
  await again()
  await tab(page, 'Track record')
  await expect(page.getByRole('alert')).toContainText('the disk is full')
  await page.evaluate(() => (window.__stand.failLog = false))
  await page.getByRole('button', { name: 'Try again' }).click()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect.poll(async () => (await stand(page)).log!.length).toBeGreaterThan(log.length)

  await page.locator('aside').getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('button', { name: 'Delete the log…' }).click()
  await page.getByRole('button', { name: 'Delete the log', exact: true }).click()
  await expect(page.getByText('The log is deleted and switched off.')).toBeVisible()
  expect((await stand(page)).log).toBeNull()
})

test('a prediction is settled by the person, and the score waits for ten', async ({ page }) => {
  await ownFile(page)
  await outlook(page)
  // Nine settled and one due, as an earlier log would hold them.
  const entry = (i: number) => ({ v: 1, id: `p-20260101-000000-0${i}`, kind: 'prediction', made: '2026-01-01T00:00:00Z', app: '0.20.0', instructions: 'built-in-1', question: `Old question ${i}`, settles: '2026-06-01', rule: 'A page.', start: 60, start_from_record: true, years_of_record: 20, adjustments: [], chance: 70, against: [], change_mind: '' })
  const done = (i: number) => ({ v: 1, id: `r-${i}`, kind: 'outcome', made: '2026-06-02T00:00:00Z', prediction: `p-20260101-000000-0${i}`, result: i < 7 ? 'yes' : 'no', evidence: 'A figure' })
  const text = [...Array(10).keys()].map((i) => JSON.stringify(entry(i))).concat([...Array(9).keys()].map((i) => JSON.stringify(done(i))), 'not json').join('\n') + '\n'
  await page.evaluate((t) => (window.__stand.log = t), text)
  await page.locator('aside').getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('checkbox', { name: /^Keep a prediction log/ }).check()
  await page.locator('aside nav').getByRole('button', { name: 'Positioning' }).click()
  await tab(page, 'Track record')
  await expect(page.getByText('9 settled so far. A score means something from 10.')).toBeVisible()
  await expect(page.getByText('Entries that could not be read and are left out: 1.')).toBeVisible()
  await page.getByRole('group', { name: 'Old question 9' }).getByRole('button', { name: 'Came true' }).click()
  await expect(page.getByText(/^8 of 10 settled predictions came true/)).toBeVisible()
  // Claude learns from the record; nothing counts until it is accepted, and it can be undone.
  await page.getByRole('button', { name: 'Ask Claude what to learn' }).click()
  await expect(page.getByText('Based on 1 log entries')).toBeVisible()
  await page.getByRole('button', { name: 'Accept' }).click()
  await expect(page.getByText(/in use$/)).toBeVisible()
  await page.getByRole('button', { name: 'Go back one version' }).click()
  await expect(page.getByText(/in use$/)).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Use this one' })).toBeVisible()
  expect((await stand(page)).log!.match(/"kind":"instructions"/g)).toHaveLength(2)
})
