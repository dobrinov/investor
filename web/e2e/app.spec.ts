import { expect, test } from '@playwright/test'

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('investor.language', 'en'))
})

test('the overview shows net worth and switches between kinds of holdings', async ({ page }) => {
  await page.goto('/app/#example')
  await expect(page.getByRole('heading', { name: 'Net worth' })).toBeVisible()
  await expect(page.getByRole('img', { name: /Stocks & funds/ })).toBeVisible()
  await page.getByRole('tab', { name: /Banks/ }).click()
  await expect(page.getByRole('heading', { name: 'Bank accounts' })).toBeVisible()
  await page.getByRole('tab', { name: /Stocks & funds/ }).click()
  await expect(page.getByRole('heading', { name: 'Holdings' })).toBeVisible()
})

test('a row menu opens the price editor', async ({ page }) => {
  await page.goto('/app/#example')
  await page.getByRole('button', { name: 'More for AAPL' }).click()
  await page.getByRole('menuitem', { name: 'Update price' }).click()
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(page.getByRole('textbox', { name: /AAPL/ })).toBeVisible()
})

test('settings has the language picker', async ({ page }) => {
  await page.goto('/app/#example/settings')
  await page.getByRole('combobox', { name: 'Language' }).selectOption('de')
  await expect(page.getByRole('heading', { name: 'Einstellungen' })).toBeVisible()
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 } })

  test('nothing is wider than the screen', async ({ page }) => {
    for (const path of ['/app/#example', '/app/#example/trade', '/app/#example/tax']) {
      await page.goto(path)
      await page.waitForLoadState('networkidle')
      const [width, scroll] = await page.evaluate(() => [innerWidth, document.documentElement.scrollWidth])
      expect(scroll, path).toBeLessThanOrEqual(width)
    }
  })

  test('the top bar sits above the content', async ({ page }) => {
    await page.goto('/app/#example')
    const bar = await page.locator('header.topbar').boundingBox()
    expect(bar?.width).toBe(390)
  })
})

test('your own AI tool can read the file and record a change you approve', async ({ page }) => {
  // Stands in for the desktop app: hands the web view MCP requests and keeps its replies.
  await page.addInitScript(() => {
    const jobs = [
      { id: 1, message: { jsonrpc: '2.0', id: 'a', method: 'initialize', params: { protocolVersion: '2025-06-18', clientInfo: { name: 'test-tool' } } } },
      { id: 2, message: { jsonrpc: '2.0', id: 'b', method: 'tools/call', params: { name: 'portfolio', arguments: {} } } },
      { id: 3, message: { jsonrpc: '2.0', id: 'c', method: 'tools/call', params: { name: 'record_trade', arguments: { side: 'buy', broker: 'IBKR', symbol: 'VWCE', units: '10', price: '131.40', commission: '1.25' } } } },
    ]
    const w = window as unknown as Record<string, unknown>
    const replies: Record<number, unknown> = {}
    w.__replies = replies
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { id: number; reply: unknown }) => {
        if (cmd === 'bridge_next') {
          await new Promise((r) => setTimeout(r, 100))
          return jobs.shift() ?? (await new Promise((r) => setTimeout(r, 2000)), null)
        }
        if (cmd === 'bridge_reply') replies[args.id] = args.reply
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.getByRole('button', { name: 'Assistant' }).click()
  await page.getByRole('tab', { name: /Your AI tool/ }).click()
  await page.getByRole('button', { name: 'Turn on' }).click()
  await expect(page.getByText('test-tool wants to:')).toBeVisible()
  await expect(page.locator('#assistant').getByText('Record a trade')).toBeVisible()
  const replies = () => page.evaluate(() => (window as unknown as { __replies: Record<number, { result?: { content: { text: string }[] } }> }).__replies)
  expect(Object.keys(await replies())).toEqual(['1', '2'])
  await page.getByRole('button', { name: 'Approve' }).click()
  await expect.poll(async () => (await replies())[3]?.result?.content[0].text ?? '').toContain('"recorded": true')
  await expect(page.getByRole('row', { name: /VWCE/ }).getByRole('cell').nth(2)).toHaveText('55')
})

test('the tax screen says what to type into the return, with holdings at year end', async ({ page }) => {
  await page.goto('/app/#example/tax')
  const declaration = page.locator('.declaration')
  await expect(declaration.getByRole('heading', { name: 'Your declaration for 2026' })).toBeVisible()
  const holdings = declaration.locator('.form-part', { hasText: 'Приложение 8, Част I' }).filter({ hasNotText: 'Част III' })
  await expect(holdings.getByRole('cell', { name: /Vanguard FTSE All-World/ })).toBeVisible()
  await expect(holdings.getByText('Bitcoin')).toHaveCount(0)
  await expect(declaration.locator('.form-part', { hasText: 'code 508' }).first().getByRole('button', { name: /Copy 1044.00/ })).toBeVisible()
})

test('entries, tax notes and the example read in the chosen language', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('investor.language', 'bg'))
  await page.goto('/app/#example')
  await expect(page.getByText('Продажба 10 VWCE за 1280 EUR')).toBeVisible()
  await page.getByRole('tab', { name: /Банки/ }).click()
  await expect(page.getByRole('cell', { name: 'Спестовна сметка' }).first()).toBeVisible()
  await page.getByRole('navigation', { name: 'Основна навигация' }).or(page.locator('aside nav')).first().getByRole('button', { name: 'Данъци и отчитане' }).click()
  await expect(page.getByText(/Работен вариант\. Капиталови печалби/)).toBeVisible()
})

test('every description the app writes has a translation', async ({ page }) => {
  // Fails when the core's wording changes and the patterns in describe.ts no longer match.
  await page.addInitScript(() => localStorage.setItem('investor.language', 'bg'))
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Главна книга' }).click()
  const lines = await page.locator('main th[scope=row] button').allTextContents()
  expect(lines.length).toBeGreaterThan(10)
  const english = lines.filter((l) => /^(Buy|Sell|Deposit|Withdrawal|Dividend|Withholding|Fee|Interest|Convert|Bought|Sold|Opening balance)\b|: (opening balance|balance now|paid|owed)\b/.test(l))
  expect(english).toEqual([])
})

test('a debt comes off net worth and shows when it will be paid off', async ({ page }) => {
  await page.goto('/app/#example')
  await expect(page.getByRole('term').filter({ hasText: 'Debt' })).toBeVisible()
  await page.getByRole('tab', { name: /Debt/ }).click()
  const row = page.getByRole('row', { name: /Car loan/ })
  await expect(row).toContainText('6.9%')
  await expect(row).toContainText('€8,400.00')
  await expect(row).toContainText(/\d+ y \d+ m/)
})

test('crypto sales get their own part of the declaration', async ({ page }) => {
  await page.goto('/app/#example/tax')
  const crypto = page.locator('.declaration .form-part', { hasText: 'code 5082' })
  await expect(crypto.getByRole('row')).toHaveCount(2)
  await expect(page.getByRole('row', { name: /BTC/ }).getByText('Crypto')).toBeVisible()
  await expect(page.getByRole('row', { name: /BTC/ }).getByText('Taxable')).toBeVisible()
})

test('any password is allowed, with advice on how strong it is', async ({ page }) => {
  await page.goto('/app/')
  await page.getByRole('button', { name: 'Create a new file' }).click()
  const password = page.getByLabel('Password', { exact: true })
  await password.fill('password')
  await expect(page.getByText('Very weak')).toBeVisible()
  await expect(page.getByText(/common password/)).toBeVisible()
  await password.fill('river lamp quiet orbit')
  await expect(page.getByText(/Strong|Very strong/).first()).toBeVisible()
  await password.fill('abc')
  await page.getByLabel('Repeat password').fill('abc')
  await expect(page.getByText('Use at least 10 characters.')).toHaveCount(0)
})

test('crypto has its own tab and slice of net worth', async ({ page }) => {
  await page.goto('/app/#example')
  await expect(page.getByRole('img', { name: /Crypto/ })).toBeVisible()
  await expect(page.getByRole('row', { name: /BTC/ })).toHaveCount(0)
  await page.getByRole('tab', { name: /Crypto/ }).click()
  await expect(page.getByRole('row', { name: /BTC/ })).toBeVisible()
  await expect(page.getByRole('row', { name: /VWCE/ })).toHaveCount(0)
})

test('Settings shows the version and checks for updates on demand', async ({ page }) => {
  await page.addInitScript(() => {
    ;(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string) => {
        if (cmd === 'app_version') return '0.6.0'
        if (cmd === 'update_check') return { version: '0.7.0' }
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        return null
      },
    }
  })
  await page.goto('/app/#example/settings')
  await expect(page.getByText('This is version 0.6.0.')).toBeVisible()
  await page.getByRole('button', { name: 'Check for updates' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Investor 0.7.0 is available.' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Restart to update' }).first()).toBeVisible()
})

test('you plan an investment as several trades, record them, tick them off and finish the plan', async ({ page }) => {
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Plan an investment' }).click()
  const bonus = page.getByRole('article', { name: 'Invest the year-end bonus' })
  await expect(bonus.getByText('1 of 2 placed')).toBeVisible()

  // Recording the open trade fills the form from the plan and ticks it off.
  await bonus.getByRole('button', { name: 'Record', exact: true }).last().click()
  await expect(page.getByText('Recording a trade from “Invest the year-end bonus”')).toBeVisible()
  await page.getByRole('button', { name: 'Record trade' }).first().click()
  await expect(bonus.getByText('2 of 2 placed')).toBeVisible()
  await expect(bonus.getByRole('button', { name: /Recorded as JE-/ })).toBeVisible()

  await bonus.getByRole('button', { name: 'Mark as done' }).click()
  await expect(page.getByText('Done (1)')).toBeVisible()

  // A plan of your own, changed later.
  await page.getByRole('button', { name: 'New plan' }).click()
  const editor = page.locator('form.plan.editing')
  await editor.getByLabel('Name').fill('Start with two funds')
  await editor.getByLabel('Why').fill('Split the savings')
  await editor.getByLabel('Symbol').fill('VWCE')
  await editor.getByLabel('Amount').fill('300')
  await editor.getByRole('button', { name: 'Add a trade' }).click()
  await editor.getByLabel('Symbol').nth(1).fill('vuaa')
  await editor.getByLabel('Units').nth(1).fill('2')
  await editor.getByRole('button', { name: 'Save' }).click()
  const own = page.getByRole('article', { name: 'Start with two funds' })
  await expect(own.getByText('0 of 2 placed')).toBeVisible()
  await expect(own.getByText('Split the savings')).toBeVisible()
  await own.getByRole('checkbox', { name: 'Placed: VUAA' }).check()
  await expect(own.getByText('1 of 2 placed')).toBeVisible()
  await own.getByRole('button', { name: 'Edit' }).click()
  await editor.getByLabel('Name').fill('Two funds, slowly')
  await editor.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('article', { name: 'Two funds, slowly' }).getByText('1 of 2 placed')).toBeVisible()

  // A symbol opens quick details.
  await page.getByRole('article', { name: 'Two funds, slowly' }).getByRole('button', { name: 'VWCE' }).click()
  const pop = page.getByRole('dialog', { name: 'VWCE' })
  await expect(pop.getByText(/units at IBKR/)).toBeVisible()
  await expect(pop.getByRole('button', { name: /Details on justETF/ })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(pop).toHaveCount(0)
})

test('a new bank balance says where the money came from, and the ledger shows the entry beside the list', async ({ page }) => {
  await page.goto('/app/#example')
  await page.getByRole('tab', { name: /Banks/ }).click()
  await page.getByRole('button', { name: 'More for Wise GBP' }).click()
  await page.getByRole('menuitem', { name: 'Update balance' }).click()
  await page.getByRole('textbox', { name: 'Balance in GBP' }).fill('2510')
  const from = page.getByRole('combobox', { name: /Where the .* came from/ })
  await expect(from.locator('option')).toHaveText(['From outside Investor (money put in)', 'Interest the bank paid'])
  await from.selectOption({ label: 'Interest the bank paid' })
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(page.getByRole('combobox', { name: /Where the/ })).toHaveCount(0)

  await page.locator('aside nav').getByRole('button', { name: 'General ledger' }).click()
  await page.getByRole('button', { name: 'Interest 10 GBP' }).click()
  const panel = page.getByRole('complementary', { name: 'Interest 10 GBP' })
  await expect(panel.getByRole('button', { name: 'Income:Interest' })).toBeVisible()
  await page.getByRole('searchbox', { name: 'Search' }).fill('nothing like this')
  await expect(page.getByText('No entries match.')).toBeVisible()
  await page.getByRole('button', { name: 'Clear filters' }).click()
  await expect(page.getByRole('button', { name: 'Interest 10 GBP' })).toBeVisible()
})

// Stands in for the desktop app with Claude Code set up in the assistant.
const claudeCode = (answer: string) => `
  localStorage.setItem('investor.assistant-model', JSON.stringify({ kind: 'claude_code', url: '', model: 'Claude Code', apiKey: '' }))
  const asked = []
  window.__asked = asked
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
      if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
      if (cmd === 'model_request') return { status: 404, body: '' }
      if (cmd === 'claude_code_ask') {
        asked.push(args)
        return ${JSON.stringify(answer)}
      }
      return null
    },
  }
`
type Asked = { system: string; prompt: string; web?: boolean }
const asked = (page: import('@playwright/test').Page) => page.evaluate(() => (window as unknown as { __asked: Asked[] }).__asked)

test('positioning shows where your mix sits and moves you can add to a plan', async ({ page }) => {
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Positioning' }).click()
  await expect(page.getByRole('heading', { name: 'Positioning', level: 1 })).toBeVisible()
  await page.getByRole('tab', { name: 'Conditions' }).click()
  await expect(page.getByText('Today’s conditions have not been read yet.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Your mix in these conditions' })).toBeVisible()
  await expect(page.getByRole('row', { name: /VWCE/ }).getByRole('combobox')).toHaveValue('world_stocks')
  // On the website there is no Claude Code: the reading is set by hand.
  await expect(page.getByRole('button', { name: 'Update with Claude' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Set by hand' }).click()
  await page.getByRole('slider', { name: /^Inflation/ }).evaluate((el: HTMLInputElement) => {
    el.value = '1.5'
    el.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await page.getByRole('button', { name: 'Save reading' }).click()
  await expect(page.getByText(/^Set by you on/)).toBeVisible()
  await expect(page.locator('.forces').getByText('Strongly rising')).toBeVisible()

  await page.getByRole('button', { name: 'Stagflation', pressed: false }).first().click()
  const move = page.locator('article.move').first()
  await expect(move.getByRole('heading')).toBeVisible()
  await expect(move.getByText(/→/).first()).toBeVisible()
  const title = await move.getByRole('heading').textContent()
  const ticker = move.getByRole('textbox', { name: 'Which instrument to buy' })
  if (await ticker.count()) {
    await move.getByRole('button', { name: 'Add to plan' }).click()
    await expect(page.getByText('Type the ticker of the instrument you would buy first.')).toBeVisible()
    await ticker.fill('sgld')
  }
  await move.getByRole('button', { name: 'Add to plan' }).click()
  await expect(move.getByText('In your plans on Plan an investment')).toBeVisible()
  await move.getByRole('button', { name: 'Open the plan' }).click()
  await expect(page.getByRole('article', { name: title! })).toBeVisible()
})

test('Claude reads the markets for positioning without seeing your holdings, and you accept it', async ({ page }) => {
  const reading = { date: '2026-12-21', levels: { growth: -0.4, inflation: 0.3, real_rates: 0.3, stress: 0.6, dollar: -0.5, printing: 0.8 }, notes: [{ force: 'growth', why: 'Euro area PMI at 48.', source: 'https://example.org/pmi' }] }
  await page.addInitScript(claudeCode(JSON.stringify(reading)))
  await page.goto('/app/#example/positioning')
  await page.getByRole('tab', { name: 'Conditions' }).click()
  await page.getByRole('button', { name: 'Update with Claude' }).click()
  await expect(page.getByText(/Claude’s new reading/)).toBeVisible()
  await expect(page.getByText('Euro area PMI at 48.')).toBeVisible()
  const [call] = await asked(page)
  expect(call.web).toBe(true)
  expect(call.prompt).not.toContain('VWCE')
  expect(call.system + call.prompt).not.toMatch(/units|portfolio|net worth/i)
  await page.getByRole('button', { name: 'Accept new reading' }).click()
  await expect(page.getByText(/^Read by Claude on/)).toBeVisible()
  await page.getByText('Why these levels').click()
  await expect(page.getByRole('link', { name: 'example.org' })).toBeVisible()
})

test('positions are grouped by type, and trying changes shows today against after', async ({ page }) => {
  await page.goto('/app/#example/positioning')
  await page.getByRole('tab', { name: 'Conditions' }).click()
  const mix = page.getByRole('region', { name: 'Your mix in these conditions' })
  for (const type of ['Stocks', 'Bonds', 'Cash']) await expect(mix.getByRole('rowheader', { name: type, exact: true })).toBeVisible()
  await mix.getByRole('button', { name: 'Try changes' }).click()
  await expect(mix.getByRole('status')).toHaveCount(0)
  await mix.getByRole('button', { name: 'Try less VWCE' }).click()
  const row = mix.getByRole('row', { name: /VWCE/ })
  await expect(row).toContainText('▼ decrease by')
  await expect(row).toContainText('→')
  await expect(mix.getByRole('status')).toContainText('goes to cash')
  // More than the cash there is asks for new money, and shows as an increase.
  await mix.getByRole('spinbutton', { name: /^Change in VWCE/ }).fill('900000')
  await mix.getByRole('spinbutton', { name: /^Change in VWCE/ }).press('Tab')
  await expect(row).toContainText('▲ increase by €900,000.00')
  await expect(mix.getByRole('status')).toContainText('new money needed')
  // No more can be sold than is held.
  await mix.getByRole('spinbutton', { name: /^Change in VWCE/ }).fill('-900000')
  await mix.getByRole('spinbutton', { name: /^Change in VWCE/ }).press('Tab')
  await expect(row).toContainText('→ 0%')
  await mix.getByRole('button', { name: 'Start over' }).click()
  await expect(mix.getByRole('status')).toHaveCount(0)
  await mix.getByRole('button', { name: 'Stop trying' }).click()
  await expect(row.getByRole('combobox')).toHaveValue('world_stocks')
})

test('Claude explains price changes from public pages, sent no amounts', async ({ page }) => {
  const answer = {
    explanations: [
      { symbol: 'VWCE', certainty: 'reported', reasons: [{ why: 'World shares rose after the rate cut.', source: 'https://example.org/markets' }, { why: 'A reason without a page.', source: '' }] },
      { symbol: 'AAPL', certainty: 'reported', reasons: [{ why: 'Only my own knowledge.', source: 'none' }] },
      { symbol: 'BTC', certainty: 'mismatch', reasons: [{ why: 'Public closes rose less.', source: 'https://example.com/btc' }] },
    ],
  }
  await page.addInitScript(claudeCode(JSON.stringify(answer)))
  await page.goto('/app/#example/positioning')
  await page.getByRole('tab', { name: 'Conditions' }).click()
  const card = page.getByRole('region', { name: 'What moved your holdings' })
  await card.getByRole('combobox', { name: 'Period' }).selectOption('365')
  await expect(card.getByRole('rowheader', { name: 'Stocks' })).toBeVisible()
  await expect(card.getByRole('row', { name: /VWCE/ })).toContainText('%')
  await card.getByRole('button', { name: 'Explain with Claude' }).click()
  await expect(card.getByText('World shares rose after the rate cut.')).toBeVisible()
  await expect(card.getByText('Reported reason')).toHaveCount(1)
  await expect(card.getByRole('link', { name: 'example.org' })).toBeVisible()
  await expect(card.getByText('Check this price: public prices differ')).toHaveCount(1)
  await expect(card.getByText('Likely reason')).toHaveCount(0)
  // A reason without a page is dropped, and what is left without one is said to be unclear.
  await expect(card.getByText('A reason without a page.')).toHaveCount(0)
  await expect(card.getByText('Only my own knowledge.')).toHaveCount(0)
  await expect(card.getByText('Claude found no clear reason for this change.').first()).toBeVisible()
  const [call] = await asked(page)
  expect(call.web).toBe(true)
  expect(call.prompt).toContain('"change_pct"')
  expect(call.prompt).not.toMatch(/"units"|"value"|"cost"|"effect"|"price"/)
})

test('without Claude Code price changes still show, with how to get the reasons', async ({ page }) => {
  await page.goto('/app/#example/positioning')
  await page.getByRole('tab', { name: 'Conditions' }).click()
  const card = page.getByRole('region', { name: 'What moved your holdings' })
  await card.getByRole('combobox', { name: 'Period' }).selectOption('365')
  await expect(card.getByRole('row', { name: /VWCE/ })).toBeVisible()
  await expect(card.getByRole('button', { name: 'Explain with Claude' })).toHaveCount(0)
  await expect(card.getByText(/choose Claude Code in the assistant/)).toBeVisible()
})

test('Claude updates prices from public pages once you accept, sent only tickers', async ({ page }) => {
  const found = { prices: [{ symbol: 'VWCE', price: '150.10', currency: 'EUR', date: new Date().toISOString().slice(0, 10), source: 'https://www.boerse-frankfurt.de/etf/vwce' }], rates: [] }
  await page.addInitScript(claudeCode(JSON.stringify(found)))
  await page.goto('/app/#example')
  await page.getByRole('button', { name: 'Update prices with Claude' }).click()
  await expect(page.getByRole('heading', { name: 'Prices Claude found' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'boerse-frankfurt.de' })).toBeVisible()
  const [call] = await asked(page)
  expect(call.web).toBe(true)
  expect(call.prompt).toContain('VWCE')
  expect(call.prompt).not.toMatch(/"units"|"value"|"cost"/)
  await page.getByRole('button', { name: 'Accept prices' }).click()
  await expect(page.getByText('Prices updated.')).toBeVisible()
  await expect(page.getByRole('row', { name: /^VWCE/ })).toContainText('€150.10')
})

test('the portfolio map shows every holding as a tile, coloured by gain, fit or kind', async ({ page }) => {
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Portfolio map' }).click()
  await expect(page.getByRole('heading', { name: 'Portfolio map', level: 1 })).toBeVisible()
  const tile = page.getByRole('button', { name: /^World stocks: VWCE/ })
  await expect(tile).toBeVisible()
  // Cash and the private stake keep their value, so they are named below the map, not drawn.
  await expect(page.getByRole('button', { name: /^Cash:/ })).toHaveCount(0)
  await expect(page.getByText(/Not shown, as their value does not change with the markets: Cash .*Startup stake/)).toBeVisible()
  await page.getByRole('button', { name: 'Kind' }).click()
  await expect(page.getByText('Real assets')).toBeVisible()
  await tile.click()
  await expect(page.getByRole('status')).toContainText('VWCE')
  await page.getByText('Show as a table').click()
  await expect(page.getByRole('row', { name: /VWCE/ })).toBeVisible()
})

test('the assistant records a transfer with Claude Code once you approve', async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('investor.assistant-model', JSON.stringify({ kind: 'claude_code', url: '', model: 'Claude Code', apiKey: '' }))
    const w = window as unknown as Record<string, unknown>
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { prompt: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          if (args.prompt.includes('Result of move_money')) return 'Recorded: 500 EUR moved to IBKR.'
          return 'I will record it.\n\n```tool\n{"name": "move_money", "args": {"from": "Savings account", "to": "IBKR", "amount": "500", "currency": "EUR", "fee": "2"}}\n```'
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.getByRole('button', { name: 'Assistant' }).click()
  await page.getByRole('textbox', { name: 'Ask about your portfolio…' }).fill('Move 500 EUR from my savings account to IBKR, with a 2 EUR fee')
  await page.getByRole('button', { name: 'Send' }).click()
  await expect(page.getByText('I will record it.')).toBeVisible()
  await expect(page.getByText('```tool')).toHaveCount(0)
  await page.getByRole('button', { name: 'Approve' }).click()
  await expect(page.getByText('Recorded: 500 EUR moved to IBKR.')).toBeVisible()
  await page.locator('aside nav').getByRole('button', { name: 'General ledger' }).click()
  await page.getByPlaceholder(/filter|search/i).fill('Transfer')
  await expect(page.getByRole('button', { name: 'Transfer 500 EUR from Savings account to IBKR' })).toBeVisible()
})
