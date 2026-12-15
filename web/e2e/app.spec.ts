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

test('on the website the CFO explains it needs the desktop app', async ({ page }) => {
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await expect(page.getByRole('link', { name: 'Download the desktop app' })).toBeVisible()
})

test('your CFO reads the whole picture, briefs you and answers follow-ups', async ({ page }) => {
  // Stands in for the desktop app with a model on this computer.
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const sent: string[] = []
    w.__sent = sent
    const briefing = {
      headline: 'You are in good shape, but the car loan costs more than your investments earn.',
      summary: 'Net worth is healthy and the emergency fund is covered.',
      actions: [
        { title: 'Pay down the car loan', why: 'It costs 6.9% a year.', impact: 'A sure 6.9% return', priority: 'now' },
        { title: 'Invest idle cash', why: 'Cash above the emergency fund loses value.', impact: 'Growth over time', priority: 'soon' },
      ],
      watch: ['A large share in one fund'],
      risks: [{ area: 'Market fall', level: 'high', summary: 'A 30% fall would cost about 9,000 EUR.', action: 'Keep the emergency fund in cash.' }, { area: 'Currency', level: 'low', summary: 'Almost all in EUR.', action: 'Nothing needed.' }],
      questions: ['Do I want to keep the car loan?'],
    }
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { request?: { method: string; url: string; body?: { messages: { content: string }[] } } }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd !== 'model_request') return null
        const req = args.request!
        if (req.method === 'GET') return { status: 200, body: req.url.includes('11434') ? JSON.stringify({ models: [{ name: 'fake:latest' }] }) : '{}' }
        const text = req.body!.messages.map((m) => m.content).join('\n')
        sent.push(text)
        const content = text.includes('Write a short briefing') ? '```json\n' + JSON.stringify(briefing) + '\n```' : 'Paying it down first is a sure return; keep the emergency fund intact.'
        return { status: 200, body: JSON.stringify({ choices: [{ message: { content } }] }) }
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use fake:latest/ }).click()
  await expect(page.getByText('Nothing leaves this computer.')).toBeVisible()
  await page.getByRole('button', { name: 'Get a briefing' }).click()
  await expect(page.getByRole('heading', { name: /car loan costs more/ })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Pay down the car loan' })).toBeVisible()
  const sent = () => page.evaluate(() => (window as unknown as { __sent: string[] }).__sent)
  // The model gets the app's own figures, including the signals.
  expect((await sent())[0]).toContain('"high_interest_debt"')
  expect((await sent())[0]).toContain('"if_markets_fall_30_percent"')
  const risks = page.getByRole('region', { name: 'Your risks' })
  await expect(risks.getByText('A 30% fall would cost about 9,000 EUR.')).toBeVisible()
  await expect(risks.getByText('High', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Ask about this' }).first().click()
  await expect(page.getByText('Paying it down first is a sure return')).toBeVisible()
  expect((await sent())[1]).toContain('virtual CFO')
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

test('your CFO can use Claude Code with your own sign-in', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const asked: { system: string; prompt: string }[] = []
    w.__asked = asked
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string; request?: { method: string } }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          asked.push(args)
          return JSON.stringify({ headline: 'The car loan comes first.', summary: '', actions: [{ title: 'Pay down the car loan', why: '6.9%', impact: 'sure return', priority: 'now' }], watch: [], questions: [] })
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await expect(page.getByText('Your figures are sent to Anthropic (Claude Code).')).toBeVisible()
  await page.getByRole('button', { name: 'Get a briefing' }).click()
  await expect(page.getByRole('heading', { name: 'The car loan comes first.' })).toBeVisible()
  const asked = await page.evaluate(() => (window as unknown as { __asked: { system: string; prompt: string }[] }).__asked)
  expect(asked[0].system).toContain('virtual CFO')
  expect(asked[0].prompt).toContain('"high_interest_debt"')
})

test('your CFO draws charts in the briefing and in answers', async ({ page }) => {
  await page.addInitScript(() => {
    const briefing = {
      headline: 'You are in good shape.',
      summary: '',
      actions: [],
      watch: [],
      questions: [],
      charts: [
        { type: 'share', title: 'Where your money is', unit: 'EUR', items: [{ label: 'Securities', value: 30000 }, { label: 'Cash', value: 10000 }] },
        { type: 'bar', title: 'Emergency fund', unit: 'EUR', items: [{ label: 'Cash', value: 10000, target: 12000 }] },
        { type: 'nonsense', title: 'Dropped' },
      ],
    }
    const answer = 'Here is the trend.\n```chart\n{"type":"line","title":"Net worth","unit":"EUR","labels":["Jan","Feb","Mar"],"series":[{"name":"Net worth","values":[1,2,3]}]}\n```\nIt keeps rising.'
    ;(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') return args.system.includes('```chart') ? answer : JSON.stringify(briefing)
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await page.getByRole('button', { name: 'Get a briefing' }).click()
  const charts = page.getByRole('region', { name: 'Charts' })
  await expect(charts.locator('figure')).toHaveCount(2)
  await expect(charts.getByRole('img', { name: 'Where your money is' })).toBeVisible()
  await expect(charts.getByText('75%').first()).toBeVisible()
  await expect(charts.getByText('Emergency fund')).toBeVisible()
  await page.getByLabel('Ask about a decision').fill('How is my net worth going?')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('img', { name: 'Net worth' })).toBeVisible()
  await expect(page.getByText('It keeps rising.')).toBeVisible()
  await expect(page.getByText('```chart')).toHaveCount(0)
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

test('your CFO offers to do the bookkeeping, and Claude Code records a transfer you approve', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const asked: { system: string; prompt: string }[] = []
    w.__asked = asked
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          asked.push(args)
          if (args.prompt.includes('Result of move_money')) return 'Recorded: 500 EUR moved to IBKR.'
          return 'I will record it.\n\n```tool\n{"name": "move_money", "args": {"from": "Savings account", "to": "IBKR", "amount": "500", "currency": "EUR", "fee": "2"}}\n```'
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await expect(page.getByRole('heading', { name: 'I can do this for you' })).toBeVisible()
  await page.getByRole('button', { name: 'Record a transfer' }).click()
  await expect(page.getByText('I will record it.')).toBeVisible()
  await expect(page.getByText('```tool')).toHaveCount(0)
  await page.getByRole('button', { name: 'Approve' }).click()
  await expect(page.getByText('Recorded: 500 EUR moved to IBKR.')).toBeVisible()
  const asked = await page.evaluate(() => (window as unknown as { __asked: { system: string; prompt: string }[] }).__asked)
  expect(asked[0].system).toContain('"move_money"')

  await page.locator('aside nav').getByRole('button', { name: 'Ledger' }).click()
  await page.getByPlaceholder(/filter|search/i).fill('Transfer')
  await expect(page.getByRole('button', { name: 'Transfer 500 EUR from Savings account to IBKR' })).toBeVisible()
  await expect(page.getByText('Transfer fee 2 EUR from Savings account')).toBeVisible()
  await page.getByRole('button', { name: 'Assets:Cash:IBKR:EUR' }).first().click()
  await expect(page.getByRole('heading', { name: 'Assets:Cash:IBKR:EUR' })).toBeVisible()
  await expect(page.getByText(/postings/)).toBeVisible()
  await page.getByRole('button', { name: 'IBKR' }).click()
  await expect(page.getByRole('heading', { name: 'Assets:Cash:IBKR' })).toBeVisible()
  await page.getByRole('button', { name: /All entries/ }).click()
  await expect(page.getByRole('tab', { name: 'Journal' })).toBeVisible()
})

test('with Claude Code your CFO looks up prices and rates on the web and updates them once you approve', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const asked: { system: string; prompt: string; web?: boolean }[] = []
    w.__asked = asked
    const today = new Date().toISOString().slice(0, 10)
    const call = { name: 'update_prices', args: { prices: [{ symbol: 'VWCE', price: '150.25', currency: 'EUR', date: today, source: 'https://www.example-exchange.com/vwce' }], rates: [{ currency: 'USD', per_base: '1.25', date: today, source: 'https://www.ecb.europa.eu/rates' }] } }
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string; web?: boolean }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          asked.push(args)
          if (args.prompt.includes('Result of update_prices')) return 'Updated VWCE and the USD rate.'
          return `I looked them up.\n\n\`\`\`tool\n${JSON.stringify(call)}\n\`\`\``
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await page.getByRole('button', { name: 'Update rates and prices' }).click()
  await expect(page.getByText('I looked them up.')).toBeVisible()
  await expect(page.getByText(/VWCE · 150.25 · EUR/)).toBeVisible()
  await expect(page.getByText(/example-exchange\.com/)).toBeVisible()
  await page.getByRole('button', { name: 'Approve' }).click()
  await expect(page.getByText('Updated VWCE and the USD rate.')).toBeVisible()
  const asked = await page.evaluate(() => (window as unknown as { __asked: { system: string; web?: boolean }[] }).__asked)
  expect(asked[0].web).toBe(true)
  expect(asked[0].system).toContain('WebSearch')
  expect(asked[0].system).toContain('offer to look them up')

  await page.locator('aside nav').getByRole('button', { name: 'Overview' }).click()
  await expect(page.getByText('150.25').first()).toBeVisible()
})

test('you can ask your CFO about a journal entry, and it corrects how it is filed once you approve', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const asked: { system: string; prompt: string }[] = []
    w.__asked = asked
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          asked.push(args)
          const id = /JE-\d+/.exec(args.prompt)?.[0]
          if (args.prompt.includes('Result of reclassify_entry')) return `${id} now reads as a bank fee.`
          if (args.prompt.includes('Result of journal')) return `It is filed as a deposit.\n\n\`\`\`tool\n{"name": "reclassify_entry", "args": {"id": "${id}", "description": "Fee 2 EUR"}}\n\`\`\``
          return `\`\`\`tool\n{"name": "journal", "args": {"id": "${id}"}}\n\`\`\``
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()

  await page.locator('aside nav').getByRole('button', { name: 'Ledger' }).click()
  const entry = page.locator('aside.detail')
  const id = (await entry.locator('.num').first().textContent())!.split(' ')[0]
  await entry.getByRole('button', { name: 'Ask your CFO about this entry' }).click()
  await expect(page.getByText(`Explain journal entry ${id}`)).toBeVisible()
  await expect(page.getByText('It is filed as a deposit.')).toBeVisible()
  await page.getByRole('button', { name: 'Approve' }).click()
  await expect(page.getByText(`${id} now reads as a bank fee.`)).toBeVisible()
  const asked = await page.evaluate(() => (window as unknown as { __asked: { system: string }[] }).__asked)
  expect(asked[0].system).toContain('"reclassify_entry"')

  await page.locator('aside nav').getByRole('button', { name: 'Ledger' }).click()
  await page.getByPlaceholder(/filter|search/i).fill(id)
  await expect(page.getByRole('button', { name: 'Fee 2 EUR' })).toBeVisible()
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

test('your CFO plans an investment and saves it once you approve', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          if (args.prompt.includes('Result of save_investment')) return 'Saved your plan.'
          const plan = { name: 'Monthly ETF buys', note: 'Spread over two months', steps: [{ side: 'buy', broker: 'IBKR', symbol: 'VWCE', amount: '500', currency: 'EUR', when: '2027-01-05' }, { side: 'buy', broker: 'IBKR', symbol: 'VWCE', amount: '500', currency: 'EUR', when: '2027-02-05' }] }
          return `Here is a plan.\n\n\`\`\`tool\n${JSON.stringify({ name: 'save_investment', args: plan })}\n\`\`\``
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await page.locator('aside nav').getByRole('button', { name: 'Plan an investment' }).click()
  await page.getByRole('button', { name: 'Ask your CFO to plan' }).click()
  await expect(page.getByText('Here is a plan.')).toBeVisible()
  await page.getByRole('button', { name: 'Approve' }).click()
  await expect(page.getByText('Saved your plan.')).toBeVisible()
  await page.locator('aside nav').getByRole('button', { name: 'Plan an investment' }).click()
  await expect(page.getByRole('article', { name: 'Monthly ETF buys' }).getByText('0 of 2 placed')).toBeVisible()
})

test('your CFO asks several questions you answer one by one, and shows tables as tables', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const asked: { system: string; prompt: string }[] = []
    w.__asked = asked
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          asked.push(args)
          if (args.prompt.includes('My answers:')) return 'Thanks, that settles it.'
          const qs = [{ question: 'What is it for?', options: ['Retirement', 'Something sooner'] }, { question: 'All at once or in 6 parts?', options: ['At once', 'In 6 parts'] }, { question: 'Anything else?' }]
          return `What the simulation shows:\n\n| | No change | At once |\n|---|---|---|\n| Expected in 2046 | 1 015 979 | 1 043 583 |\n\nBefore I preview the trades:\n\n\`\`\`questions\n${JSON.stringify(qs)}\n\`\`\``
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await page.getByPlaceholder(/Ask/).first().fill('Help me invest the pounds')
  await page.getByRole('button', { name: 'Send', exact: true }).click()

  const table = page.getByRole('table').filter({ hasText: 'Expected in 2046' })
  await expect(table.getByRole('cell', { name: '1 043 583' })).toBeVisible()
  await expect(page.getByText('|---|')).toHaveCount(0)

  await page.getByRole('button', { name: 'Retirement' }).click()
  await page.getByLabel('Answer to question 2').fill('In 6 parts, monthly')
  await expect(page.getByText('2 of 3 answered')).toBeVisible()
  await page.getByRole('button', { name: 'Send answers' }).click()
  await expect(page.getByText('Thanks, that settles it.')).toBeVisible()
  await expect(page.getByText('Answers sent.')).toBeVisible()

  const asked = await page.evaluate(() => (window as unknown as { __asked: { system: string; prompt: string }[] }).__asked)
  expect(asked[0].system).toContain('the word questions')
  const last = asked.at(-1)!.prompt
  expect(last).toContain('1. What is it for?\n→ Retirement')
  expect(last).toContain('2. All at once or in 6 parts?\n→ In 6 parts, monthly')
  expect(last).not.toContain('Anything else?\n→')
})

test('answers sent while your CFO is still working wait and go out when it finishes', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const asked: { system: string; prompt: string }[] = []
    w.__asked = asked
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'claude_code_ask') {
          asked.push(args)
          if (args.prompt.includes('My answers:')) return 'Got your answers.'
          // Still working on the simulation while the questions are open.
          if (args.prompt.includes('Result of portfolio')) return await new Promise((r) => setTimeout(() => r('The simulation is done.'), 1500))
          return `While it runs:\n\n\`\`\`questions\n[{"question": "What is it for?", "options": ["Retirement"]}]\n\`\`\`\n\n\`\`\`tool\n{"name": "portfolio", "args": {}}\n\`\`\``
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await page.getByPlaceholder(/Ask/).first().fill('Help me invest')
  await page.getByRole('button', { name: 'Send', exact: true }).click()
  await page.getByRole('button', { name: 'Retirement' }).click()
  await page.getByRole('button', { name: 'Send answers' }).click()
  await expect(page.getByText('Your CFO is still working')).toBeVisible()
  await expect(page.getByText('The simulation is done.')).toBeVisible()
  await expect(page.getByText('Got your answers.')).toBeVisible()
  const asked = await page.evaluate(() => (window as unknown as { __asked: { system: string; prompt: string }[] }).__asked)
  expect(asked[0].system).toContain('suitability check')
  expect(asked.at(-1)!.prompt).toContain('→ Retirement')
})

test('your CFO proposes plans you compare, adjust and choose, with links that open', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>
    const asked: { system: string; prompt: string }[] = []
    const opened: string[] = []
    w.__asked = asked
    w.__opened = opened
    w.__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: { system: string; prompt: string; url: string }) => {
        if (cmd === 'bridge_next') return await new Promise((r) => setTimeout(() => r(null), 2000))
        if (cmd === 'claude_code_path') return '/Users/me/.local/bin/claude'
        if (cmd === 'model_request') return { status: 404, body: '' }
        if (cmd === 'open_url') return opened.push(args.url)
        if (cmd === 'claude_code_ask') {
          asked.push(args)
          if (args.prompt.includes('I adjusted and chose')) return 'Good choice; tick each part off as you place it.'
          const block = {
            title: 'Investing the bonus',
            years: 10,
            options: [
              { name: 'All at once', summary: 'Buy now.', pros: ['More time in the market'], cons: ['A fall right after hurts more'], steps: [{ side: 'buy', broker: 'IBKR', symbol: 'VWCE', amount: '3000', currency: 'EUR' }] },
              { name: 'Bonds and shares', summary: 'Half in bonds.', pros: ['Smoother'], cons: ['Grows less'], steps: [{ side: 'buy', broker: 'IBKR', symbol: 'VWCE', amount: '1500', currency: 'EUR' }, { side: 'buy', broker: 'IBKR', symbol: 'AGGH', amount: '1500', currency: 'EUR', asset: { real_return: 1, volatility: 5 } }] },
            ],
          }
          return `Two ways to go; see [the fund page](https://www.justetf.com/en/etf-profile.html?isin=IE00BK5BQT80) or https://example.org/fees.\n\n\`\`\`options\n${JSON.stringify(block)}\n\`\`\``
        }
        return null
      },
    }
  })
  await page.goto('/app/#example')
  await page.locator('aside nav').getByRole('button', { name: 'Your CFO' }).click()
  await page.getByRole('button', { name: 'Find models on this computer' }).click()
  await page.getByRole('button', { name: /Use Claude Code/ }).click()
  await page.getByPlaceholder(/Ask/).first().fill('How should I invest my bonus?')
  await page.getByRole('button', { name: 'Send', exact: true }).click()

  // Links open in the browser.
  await page.getByRole('link', { name: 'the fund page' }).click()
  await page.getByRole('link', { name: 'https://example.org/fees' }).click()
  expect(await page.evaluate(() => (window as unknown as { __opened: string[] }).__opened)).toEqual(['https://www.justetf.com/en/etf-profile.html?isin=IE00BK5BQT80', 'https://example.org/fees'])

  // Both plans and doing nothing, simulated side by side.
  const compare = page.locator('table.compare')
  await expect(compare.getByRole('columnheader', { name: 'All at once' })).toBeVisible()
  await expect(compare.getByRole('columnheader', { name: 'No change' })).toBeVisible()
  await expect(compare.getByText(/Expected in \d{4}/)).toBeVisible()
  const expected = compare.locator('tbody tr').first()
  const before = await expected.locator('td').nth(1).innerText()

  // Adjust the first plan: spread it over 3 months.
  const card = page.getByRole('article', { name: 'All at once' })
  await card.getByRole('button', { name: 'Adjust' }).click()
  await card.getByLabel('monthly parts').fill('3')
  await card.getByRole('button', { name: 'Split into' }).click()
  await expect(card.getByRole('group')).toHaveCount(3)
  await card.getByRole('button', { name: 'Done' }).click()
  await expect(card.getByText('Adjusted')).toBeVisible()
  await expect(expected.locator('td').nth(1)).not.toHaveText(before)

  await card.getByRole('button', { name: 'Choose this plan' }).click()
  await expect(card.getByText('Chosen')).toBeVisible()
  await expect(page.getByText('Good choice; tick each part off')).toBeVisible()
  const asked = await page.evaluate(() => (window as unknown as { __asked: { system: string; prompt: string }[] }).__asked)
  expect(asked[0].system).toContain('the word options')

  await card.getByRole('button', { name: 'Open the plan' }).click()
  const plan = page.getByRole('article').filter({ hasText: 'Investing the bonus: All at once' })
  await expect(plan.getByText('0 of 3 placed')).toBeVisible()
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
