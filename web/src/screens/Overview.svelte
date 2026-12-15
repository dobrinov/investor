<script lang="ts">
  import { describe } from '../lib/describe'
  import BankAccounts from '../components/BankAccounts.svelte'
  import Debts from '../components/Debts.svelte'
  import PhysicalMetals from '../components/PhysicalMetals.svelte'
  import PrivateHoldings from '../components/PrivateHoldings.svelte'
  import RowMenu from '../components/RowMenu.svelte'
  import Ticker from '../components/Ticker.svelte'
  import { tick } from 'svelte'
  import type { Entry, Valuation } from '../lib/core'
  import { date, money, rate as formatRate, units } from '../lib/format'
  import { i18n, t } from '../lib/i18n.svelte'
  import { app } from '../lib/state.svelte'
  import { available, canLookUp } from '../lib/assistant.svelte'
  import { cfo } from '../lib/cfo.svelte'
  import { ageDays, currenciesNeeded, noticed, STALE_DAYS, type Noticed } from '../lib/noticed'

  const s = $derived(app.snapshot!)
  const base = $derived(s.settings.base_currency)
  const today = new Date().toISOString().slice(0, 10)

  function total(prefix: string): number {
    return s.trial_balance
      .filter((r) => r.account === prefix || r.account.startsWith(`${prefix}:`))
      .reduce((sum, r) => sum + Number(r.debit) - Number(r.credit), 0)
  }

  const value = $derived(s.valuations.reduce((sum, v) => sum + Number(v.value ?? v.cost), 0))
  const unrealised = $derived(s.valuations.reduce((sum, v) => sum + Number(v.gain ?? 0), 0))
  const fxRates = $derived(new Map(s.fx))
  // Foreign cash at today's rate (as booked when there is none); the
  // difference from what it was booked at is a currency gain or loss.
  const cashBooked = $derived(total('Assets:Cash'))
  const inBase = (c: { currency: string; amount: string; booked: string }): number => {
    if (c.currency === base) return Number(c.amount)
    const fx = fxRates.get(c.currency)
    return fx ? Number(c.amount) * Number(fx.rate) : Number(c.booked)
  }
  const cash = $derived(s.cash.reduce((sum, c) => sum + inBase(c), 0))
  // Plus what exchanging foreign cash already gained or lost.
  const currencyEffect = $derived(cash - cashBooked - total('Income:CurrencyExchange'))
  // Private holdings at the value set by hand, else at cost.
  const open = $derived(s.private.filter((p) => p.open))
  const privately = $derived(open.reduce((sum, p) => sum + Number(p.value ?? p.cost), 0))
  const contributed = $derived(-total('Equity:Contributions'))
  const opening = $derived(-total('Equity:OpeningBalances'))
  const realised = $derived(-total('Income:CapitalGains'))
  const dividends = $derived(-total('Income:Dividends') - total('Income:Interest'))
  const fees = $derived(total('Expenses:Fees'))
  const withheld = $derived(total('Expenses:Taxes'))
  const names = $derived(new Map(s.instruments.map((i) => [i.symbol, i])))
  const recent = $derived(s.entries.slice(0, 6))
  // Coins and bars have their own tab; they still count in the totals above.
  const traded = $derived(s.valuations.filter((v) => v.broker !== 'PHYSICAL'))
  // Coins such as BTC get their own tab and slice of net worth.
  const securities = $derived(traded.filter((v) => !v.crypto))
  const coins = $derived(traded.filter((v) => v.crypto))
  const cryptoValue = $derived(coins.reduce((sum, v) => sum + Number(v.value ?? v.cost), 0))
  const fxNeeded = $derived(currenciesNeeded(s))

  // Net worth and what it is made of.
  const metals = $derived(s.valuations.filter((v) => v.broker === 'PHYSICAL').reduce((sum, v) => sum + Number(v.value ?? v.cost), 0))
  // What is owed, in the base currency; it comes off net worth.
  const owed = $derived(s.debts.reduce((sum, d) => sum + Number(d.value ?? 0), 0))
  const worth = $derived(value + cash + privately - owed)
  const putIn = $derived(contributed + opening)
  const growth = $derived(worth - putIn)
  const parts = $derived(
    [
      { key: 'securities', amount: value - metals - cryptoValue, color: 'var(--part-securities)' },
      { key: 'crypto', amount: cryptoValue, color: 'var(--part-crypto)' },
      { key: 'cash', amount: cash, color: 'var(--part-cash)' },
      { key: 'private', amount: privately, color: 'var(--part-private)' },
      { key: 'metals', amount: metals, color: 'var(--part-metals)' },
    ].filter((p) => p.amount > 0),
  )
  const percent = (part: number, whole: number) => (whole ? `${((part / whole) * 100).toFixed(1)}%` : '')
  const signed = (v: number, currency = base) => `${v >= 0 ? '+' : '−'}${money(Math.abs(v), currency)}`

  // What moved net worth since you started, beyond what you put in.
  const moved = $derived(
    [
      { key: 'investments', label: t('overview.moved.investments'), amount: unrealised + realised, help: '' },
      { key: 'currency', label: t('overview.currencyEffect'), amount: currencyEffect, help: t('overview.currencyEffectHelp') },
      { key: 'income', label: t('overview.moved.income'), amount: dividends, help: '' },
      { key: 'fees', label: t('overview.moved.fees'), amount: -fees, help: '' },
      { key: 'taxes', label: t('overview.moved.taxes'), amount: -withheld, help: '' },
    ].filter((m) => m.key === 'investments' || Math.abs(m.amount) >= 0.005),
  )

  // The oldest price behind the figures, so the date above them is honest.
  const pricesFrom = $derived(traded.map((v) => v.quote?.date).filter((d): d is string => !!d).sort()[0])
  const longToday = $derived(new Intl.DateTimeFormat(i18n.lang, { weekday: 'long', day: 'numeric', month: 'long' }).format(new Date()))

  // Things that need the person: what the app finds in the books, and what
  // the CFO's last briefing found risky.
  const found = $derived(noticed(s))
  const risks = $derived((cfo.briefing?.risks ?? []).filter((r) => r.level !== 'low'))
  type Item = { id: string; level: 'high' | 'soon'; text: string; action?: string; run?: () => void }
  const items = $derived<Item[]>([
    ...risks.map((r, i): Item => ({ id: `risk:${i}`, level: r.level === 'high' ? 'high' : 'soon', text: r.summary ? `${r.area}: ${r.summary}` : r.area, action: t('overview.seeRisks'), run: openCfo })),
    ...found.map((n): Item => ({ id: n.id, level: n.level, text: n.text, action: actionFor(n), run: () => runFor(n) })),
  ])
  let showAll = $state(false)
  const FEW = 4
  const shownItems = $derived(showAll ? items : items.slice(0, FEW))
  // How many months of spending the cash covers: worth saying when all is well.
  const spending = $derived(Number(s.plan.profile?.monthly_spending ?? 0))
  const months = $derived(spending > 0 ? Math.floor((cash / spending) * 2) / 2 : 0)

  function actionFor(n: Noticed): string {
    if (n.kind === 'price') return t('overview.updatePrice')
    if (n.kind === 'rate') return t('overview.attn.addRate')
    return t('overview.attn.showDebt')
  }

  function runFor(n: Noticed): void {
    if (n.kind === 'price') {
      const v = traded.find((x) => x.broker === n.broker && x.symbol === n.symbol)
      if (v) fixPrice(v)
    } else if (n.kind === 'rate') fixRate(n.currency)
    else showDebt()
  }

  // With a CFO set up, it can update every old price in one conversation.
  const oldPrices = $derived([...new Set(found.filter((n) => n.kind === 'price').map((n) => (n.kind === 'price' ? n.symbol : '')))])
  const cfoReady = available && !!cfo.settings

  function openCfo(): void {
    app.view = 'cfo'
    window.scrollTo(0, 0)
  }

  function askCfo(): void {
    openCfo()
    void cfo.ask(canLookUp(cfo.settings) ? t('cfo.offer.fetchAsk') : t('cfo.offer.pricesAsk', { symbols: oldPrices.join(', ') }))
  }

  function fixPrice(v: Valuation): void {
    tab = v.crypto ? 'crypto' : 'securities'
    editPrice(v)
    void tick().then(() => document.getElementById('owned-title')?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
  }

  function showDebt(): void {
    tab = 'debts'
    void tick().then(() => document.getElementById('owned-title')?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
  }

  function fixRate(currency: string): void {
    editFx(currency)
    void tick().then(() => document.getElementById('cash-title')?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
  }

  // How old a price is, in words.
  function age(iso: string): string {
    const days = ageDays(iso, today)
    if (days <= 0) return t('overview.priceToday')
    if (days === 1) return t('overview.priceYesterday')
    return t('overview.priceAge', { days })
  }

  // What an entry did to cash, when it moved one currency.
  function cashMove(e: Entry): { amount: number; currency: string } | null {
    const moves = new Map<string, number>()
    for (const p of e.postings) if (p.account.startsWith('Assets:Cash')) moves.set(p.amount.currency, (moves.get(p.amount.currency) ?? 0) + Number(p.amount.amount))
    const nonzero = [...moves].filter(([, a]) => Math.abs(a) >= 0.005)
    return nonzero.length === 1 ? { currency: nonzero[0][0], amount: nonzero[0][1] } : null
  }

  // Cash in every account: banks by their name.
  const bankNames = $derived(new Map(s.banks.map((b) => [b.id, b.name])))

  // What you own, one kind at a time.
  type Kind = 'securities' | 'crypto' | 'banks' | 'metals' | 'private' | 'debts'
  let tab = $state<Kind>('securities')
  const shown = $derived(tab === 'crypto' ? coins : securities)
  const kinds = $derived<{ id: Kind; count: number }[]>([
    { id: 'securities', count: securities.length },
    ...(coins.length ? [{ id: 'crypto' as Kind, count: coins.length }] : []),
    { id: 'banks', count: s.banks.length },
    { id: 'metals', count: new Set(s.valuations.filter((v) => v.broker === 'PHYSICAL').map((v) => v.symbol)).size },
    { id: 'private', count: s.private.length },
    { id: 'debts', count: s.debts.length },
  ])

  // Inline editors
  let editing = $state<string | null>(null)
  let price = $state('')
  let priceCurrency = $state('')
  let priceDate = $state(today)
  let editingFx = $state<string | null>(null)
  let rate = $state('')
  let rateDate = $state(today)
  let error = $state('')

  function editPrice(v: Valuation): void {
    editing = `${v.broker}:${v.symbol}`
    price = v.quote?.price.amount ?? ''
    priceCurrency = v.quote?.price.currency ?? names.get(v.symbol)?.currency ?? base
    priceDate = today
    error = ''
  }

  async function savePrice(symbol: string): Promise<void> {
    try {
      await app.setPrice(symbol, priceDate, price, priceCurrency)
      editing = null
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    }
  }

  function editFx(currency: string): void {
    editingFx = currency
    rate = fxRates.get(currency)?.rate ?? ''
    rateDate = today
    error = ''
  }

  async function saveFx(currency: string): Promise<void> {
    try {
      await app.setFxRate(currency, rateDate, rate)
      editingFx = null
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    }
  }
</script>

<header class="page-head">
  <div class="title">
    <h1>{t('nav.overview')}</h1>
    <p class="muted">
      <span class="first-up">{longToday}</span> · {t('overview.subtitle', { currency: base })}{#if pricesFrom}{' · '}{t('overview.pricesFrom', { date: date(pricesFrom) })}{/if}
    </p>
  </div>
  {#if cfoReady && oldPrices.length}<button class="btn ghost" onclick={askCfo}>{t('overview.attn.cfoPrices')}</button>{/if}
  {#if cfoReady}<button class="btn" onclick={openCfo}>{t('overview.askCfo')}</button>{/if}
</header>

{#if s.entries.length === 0}
  <section class="card empty">
    <h2>{t('overview.emptyTitle')}</h2>
    <p class="muted">{t('overview.emptyText')}</p>
    <button class="btn" onclick={() => (app.view = 'import')}>{t('overview.importFirst')}</button>
  </section>
  <BankAccounts />
  <PhysicalMetals />
  <PrivateHoldings />
  <Debts />
{:else}
  <div class="top">
    <section class="card hero" aria-labelledby="worth-title">
      <div class="worth">
        <div class="worth-main">
          <h2 id="worth-title" class="label">{t('overview.netWorth')}</h2>
          <span class="value num">{money(worth, base)}</span>
        </div>
        {#if putIn > 0}
          <span class="change" class:loss={growth < 0}>{t('overview.vsPutIn', { amount: signed(growth), percent: `${growth >= 0 ? '+' : ''}${percent(growth, putIn)}` })}</span>
        {/if}
      </div>
      {#if parts.length}
        <div class="split">
          <div class="bar" role="img" aria-label={parts.map((p) => `${t(`overview.part.${p.key}` as 'overview.part.cash')} ${percent(p.amount, worth)}`).join(', ')}>
            {#each parts as p (p.key)}<span style="flex: {p.amount}; background: {p.color}"></span>{/each}
          </div>
          <div class="legend">
            {#each parts as p (p.key)}
              <span><i style="background: {p.color}"></i>{t(`overview.part.${p.key}` as 'overview.part.cash')} <span class="num">{money(p.amount, base)}</span></span>
            {/each}
          </div>
          <dl class="muted put-in">
            <div><dt>{t('overview.putIn')}</dt><dd class="num">{money(putIn, base)}</dd></div>
            {#if owed > 0}<div><dt>{t('overview.owed')}</dt><dd class="num">−{money(owed, base)}</dd></div>{/if}
          </dl>
        </div>
      {/if}
      <div class="moved">
        <h3>{t('overview.moved')}</h3>
        <dl class="tiles">
          {#each moved as m (m.key)}
            <div title={m.help || undefined}><dt>{m.label}</dt><dd class="num" class:loss={m.amount < 0} class:up={m.amount > 0}>{signed(m.amount)}</dd></div>
          {/each}
        </dl>
      </div>
    </section>

    <section class="card noticed" aria-labelledby="noticed-title">
      <div class="noticed-head">
        <h2 id="noticed-title">{t('overview.noticed')}</h2>
        {#if items.length}<span class="pill plain num">{items.length}</span>{/if}
      </div>
      <ul>
        {#each shownItems as item (item.id)}
          <li class:high={item.level === 'high'}>
            <span class="chip {item.level}">{t(`overview.level.${item.level}`)}</span>
            <p>{item.text}</p>
            {#if item.run}<button class="btn ghost small-btn" onclick={item.run}>{item.action}</button>{/if}
          </li>
        {/each}
        {#if !items.length || (months > 0 && items.length < FEW)}
          <li>
            <span class="chip fine">{t('overview.level.fine')}</span>
            <p>{months > 0 ? t('overview.covers', { months: new Intl.NumberFormat(i18n.lang).format(months) }) : t('overview.allFine')}</p>
          </li>
        {/if}
      </ul>
      {#if items.length > FEW}
        <button class="link" onclick={() => (showAll = !showAll)}>{showAll ? t('overview.showFewer') : t('overview.showAll', { count: items.length })}</button>
      {/if}
    </section>
  </div>

  <section class="card owned" aria-labelledby="owned-title">
    <div class="owned-head">
      <h2 id="owned-title">{t('overview.owned')}</h2>
      <div class="tabs" role="tablist" aria-label={t('overview.tabs')}>
        {#each kinds as kind (kind.id)}
          <button role="tab" id="tab-{kind.id}" aria-selected={tab === kind.id} aria-controls="panel-{kind.id}" onclick={() => (tab = kind.id)}>
            {t(`overview.tab.${kind.id}` as 'overview.tab.banks')}<span class="num tab-count">{kind.count}</span>
          </button>
        {/each}
      </div>
    </div>

    <div role="tabpanel" id="panel-{tab}" aria-labelledby="tab-{tab}" class="panel">
      {#if tab === 'securities' || tab === 'crypto'}
        <h3 id="holdings-title" class="sr-only">{tab === 'crypto' ? t('overview.tab.crypto') : t('overview.holdings')}</h3>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th scope="col">{t('common.instrument')}</th><th scope="col">{t('trade.broker')}</th><th scope="col" class="right">{t('common.units')}</th>
                <th scope="col" class="right">{t('overview.cost', { currency: base })}</th><th scope="col" class="right">{t('overview.price')}</th>
                <th scope="col" class="right">{t('overview.value', { currency: base })}</th><th scope="col" class="right">{t('overview.gain')}</th><td></td>
              </tr>
            </thead>
            <tbody>
              {#each shown as v (v.broker + v.symbol)}
                {@const key = `${v.broker}:${v.symbol}`}
                <tr>
                  <td><strong class="num">{#if v.broker === 'PHYSICAL'}{v.symbol}{:else}<Ticker symbol={v.symbol} />{/if}</strong>{#if names.get(v.symbol)?.name}<span class="muted sub-line">{names.get(v.symbol)?.name}</span>{/if}</td>
                  <td>{v.broker}</td>
                  <td class="right num">{units(v.units)}</td>
                  <td class="right num">{money(v.cost)}</td>
                  <td class="right">
                    {#if v.quote}
                      <span class="num">{money(v.quote.price.amount, v.quote.price.currency)}</span>
                      <span class="sub-line age" class:stale={ageDays(v.quote.date, today) > STALE_DAYS} title="{date(v.quote.date)} · {t(`source.${v.quote.source}`)}">{age(v.quote.date)}</span>
                    {:else}
                      <span class="pill warn">{t('overview.noPrice')}</span>
                    {/if}
                  </td>
                  <td class="right num">{v.value !== undefined ? money(v.value) : v.missing_fx ? t('overview.needsRate') : '—'}</td>
                  <td class="right num" class:loss={Number(v.gain ?? 0) < 0} class:up={Number(v.gain ?? 0) > 0}>{v.gain !== undefined ? signed(Number(v.gain)) : ''}</td>
                  <td class="right">
                    <RowMenu
                      label={t('common.moreFor', { name: v.symbol })}
                      items={[
                        { label: t('overview.updatePrice'), run: () => editPrice(v) },
                        { label: t('overview.trade'), run: () => (app.view = 'trade') },
                        { label: t('overview.inLedger'), run: () => (app.view = 'ledger') },
                      ]}
                    />
                  </td>
                </tr>
                {#if editing === key}
                  <tr class="editor">
                    <td colspan="8">{@render priceForm(v)}</td>
                  </tr>
                {/if}
              {:else}
                <tr><td colspan="8" class="muted">{t('overview.noHoldings')}</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="muted small">{t('overview.pricesNote')}</p>

        <!-- On a phone the table becomes rows: what you hold, its value and gain. -->
        <ul class="holding-list">
          {#each shown as v (v.broker + v.symbol)}
            <li>
              <button class="holding" aria-expanded={editing === `${v.broker}:${v.symbol}`} onclick={() => (editing === `${v.broker}:${v.symbol}` ? (editing = null) : editPrice(v))}>
                <span class="what">
                  <strong class="num">{v.symbol}</strong>
                  <span class="muted">{units(v.units)} · {v.broker} · {#if v.quote}{money(v.quote.price.amount, v.quote.price.currency)} · {age(v.quote.date)}{:else}{t('overview.noPrice')}{/if}</span>
                </span>
                <span class="worth-cell num">
                  <span>{v.value !== undefined ? money(v.value, base) : v.missing_fx ? t('overview.needsRate') : money(v.cost, base)}</span>
                  {#if v.gain !== undefined}<span class="gain" class:loss={Number(v.gain) < 0}>{signed(Number(v.gain))}</span>{/if}
                </span>
              </button>
              {#if editing === `${v.broker}:${v.symbol}`}<div class="editor-block">{@render priceForm(v)}</div>{/if}
            </li>
          {:else}
            <li class="muted">{t('overview.noHoldings')}</li>
          {/each}
        </ul>

        {#snippet priceForm(v: Valuation)}
          <form class="price-form" onsubmit={(e) => (e.preventDefault(), savePrice(v.symbol))}>
            <label class="field">{t('overview.pricePer', { symbol: v.symbol })}<input inputmode="decimal" bind:value={price} required /></label>
            <label class="field">{t('overview.currency')}<input bind:value={priceCurrency} maxlength="3" required /></label>
            <label class="field">{t('common.date')}<input type="date" bind:value={priceDate} max={today} required /></label>
            <button class="btn">{t('common.save')}</button>
            <button type="button" class="btn ghost" onclick={() => (editing = null)}>{t('common.cancel')}</button>
          </form>
          {#if error}<p class="error" role="alert">{error}</p>{/if}
        {/snippet}
      {:else if tab === 'banks'}
        <BankAccounts />
      {:else if tab === 'metals'}
        <PhysicalMetals />
      {:else if tab === 'private'}
        <PrivateHoldings />
      {:else}
        <Debts />
      {/if}
    </div>
  </section>

  <div class="row">
    <section class="card" aria-labelledby="cash-title">
      <h2 id="cash-title">{t('overview.cashRates')}</h2>
      <div class="table-wrap">
        <table>
          <thead>
            <tr><th scope="col">{t('overview.account')}</th><th scope="col" class="right">{t('overview.balance')}</th><th scope="col" class="right">{t('overview.inBase', { currency: base })}</th></tr>
          </thead>
          <tbody>
            {#each s.cash as c (c.broker + c.currency)}
              <tr>
                <th scope="row" class="acct">{bankNames.get(c.broker) ?? `${c.broker} · ${c.currency}`}</th>
                <td class="right num">{money(c.amount, c.currency)}</td>
                <td class="right num">{c.currency === base || fxRates.has(c.currency) ? money(inBase(c), base) : t('overview.needsRate')}</td>
              </tr>
            {:else}
              <tr><td colspan="3" class="muted">{t('overview.noCash')}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>

      {#if fxNeeded.length}
        <h3 class="sub">{t('overview.rates', { currency: base })}</h3>
        <ul class="rates">
          {#each fxNeeded as c (c)}
            {@const fx = fxRates.get(c)}
            <li>
              <span class="num rate-line">1 {c} = {fx ? `${formatRate(fx.rate)} ${base}` : '—'}</span>
              {#if fx}<span class="muted small-inline">{t(`source.${fx.source}`)}, {date(fx.date)}</span>{/if}
              <button class="link" onclick={() => editFx(c)}>{t('overview.updateRate')}</button>
            </li>
            {#if editingFx === c}
              <li class="editor-block">
                <form class="price-form" onsubmit={(e) => (e.preventDefault(), saveFx(c))}>
                  <label class="field">{t('overview.rateFor', { currency: c, base })}<input inputmode="decimal" bind:value={rate} required /></label>
                  <label class="field">{t('common.date')}<input type="date" bind:value={rateDate} max={today} required /></label>
                  <button class="btn">{t('common.save')}</button>
                  <button type="button" class="btn ghost" onclick={() => (editingFx = null)}>{t('common.cancel')}</button>
                </form>
                {#if error}<p class="error" role="alert">{error}</p>{/if}
              </li>
            {/if}
          {/each}
        </ul>
      {/if}
    </section>

    <section class="card" aria-labelledby="recent-title">
      <div class="head">
        <h2 id="recent-title">{t('overview.recent')}</h2>
        <button class="link" onclick={() => (app.view = 'ledger')}>{t('overview.allEntries')}</button>
      </div>
      <ul class="recent">
        {#each recent as e (e.id)}
          {@const move = cashMove(e)}
          <li>
            <span class="muted num when">{date(e.date)}</span>
            <span class="what-e">{describe(e.description)}</span>
            {#if move}<span class="num" class:up={move.amount > 0}>{signed(move.amount, move.currency)}</span>{/if}
          </li>
        {/each}
      </ul>
    </section>
  </div>
{/if}

<style>
  .page-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }
  .title {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-right: auto;
  }
  .title p {
    margin: 0;
    font-size: 14px;
  }
  .first-up {
    display: inline-block;
  }
  .first-up::first-letter {
    text-transform: uppercase;
  }
  h1 {
    font-size: 26px;
  }
  h2 {
    font-size: 16px;
  }
  .small {
    font-size: 13px;
    margin: 10px 0 0;
  }
  .small-inline {
    font-size: 12px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    gap: 12px;
    align-items: flex-start;
    padding: 32px;
  }
  .empty p {
    margin: 0;
    max-width: 560px;
    line-height: 1.55;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    gap: 20px;
    align-items: stretch;
  }
  .hero {
    flex: 2 1 560px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 24px;
  }
  .worth {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 8px 24px;
  }
  .worth-main {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .label {
    font-size: 13px;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .value {
    font-size: 44px;
    font-weight: 500;
    letter-spacing: -0.02em;
    line-height: 1.1;
  }
  .change {
    font-size: 15px;
    font-weight: 600;
    color: var(--gain);
    padding-bottom: 8px;
  }
  .split {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .bar {
    display: flex;
    gap: 2px;
    height: 14px;
    border-radius: 7px;
    overflow: hidden;
  }
  .bar span {
    min-width: 4px;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 28px;
    font-size: 14px;
    color: var(--ink-2);
  }
  .legend > span {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .legend i {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
  .put-in {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 20px;
    font-size: 13px;
  }
  .put-in div {
    display: flex;
    gap: 6px;
  }
  .put-in dd {
    margin: 0;
    color: var(--ink-2);
  }
  .moved {
    border-top: 1px solid var(--line-soft);
    padding-top: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .moved h3 {
    font-size: 14px;
  }
  .tiles {
    margin: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 12px;
  }
  .tiles div {
    background: var(--surface-2);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .tiles dt {
    font-size: 13px;
    color: var(--muted);
  }
  .tiles dd {
    margin: 0;
    font-size: 18px;
  }
  .up {
    color: var(--gain);
  }
  .loss {
    color: var(--warn);
  }
  .noticed {
    flex: 1 1 300px;
    min-width: 0;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .noticed-head {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .noticed-head h2 {
    margin-right: auto;
  }
  .noticed ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .noticed li {
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }
  .noticed li.high {
    border-color: var(--warn-line);
    background: var(--warn-soft);
  }
  .noticed li p {
    margin: 0;
    font-size: 14px;
    line-height: 1.45;
  }
  .chip {
    font-size: 12px;
    font-weight: 600;
    border-radius: 10px;
    padding: 2px 8px;
  }
  .chip.high {
    color: var(--warn-ink);
    background: var(--warn-tint);
  }
  .chip.soon {
    color: var(--accent-strong);
    background: var(--accent-tint);
  }
  .chip.fine {
    color: var(--ink-2);
    background: var(--line-soft);
  }
  .link {
    align-self: flex-start;
    border: 0;
    padding: 0;
    background: none;
    color: var(--accent);
    font: 500 14px var(--sans);
    cursor: pointer;
  }
  .link:hover {
    color: var(--accent-strong);
    text-decoration: underline;
  }
  .owned {
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .owned-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }
  .owned-head h2 {
    margin-right: auto;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 3px;
    background: var(--surface-2);
    border: 1px solid var(--line-soft);
    border-radius: 8px;
  }
  .tabs button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 34px;
    padding: 0 12px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink-2);
    font: 13px var(--sans);
    cursor: pointer;
  }
  .tabs button:hover {
    background: var(--surface);
  }
  .tabs button[aria-selected='true'] {
    background: var(--surface);
    color: var(--ink);
    font-weight: 600;
    box-shadow: 0 1px 2px rgb(17 24 33 / 0.12);
  }
  .tab-count {
    font-size: 12px;
    color: var(--muted);
  }
  /* The other kinds bring their own card; inside this one it would double up. */
  .panel > :global(.card) {
    border: 0;
    padding: 0;
    background: none;
  }
  .sub-line {
    display: block;
    font-size: 13px;
  }
  .age {
    font-size: 12px;
    color: var(--muted);
  }
  .age.stale {
    color: var(--warn-ink);
  }
  .small-btn {
    white-space: nowrap;
    min-height: 40px;
    padding: 0 14px;
  }
  .editor td {
    background: var(--surface-2);
  }
  .price-form {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: flex-end;
  }
  .price-form .field {
    width: 160px;
  }
  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
    gap: 20px;
    align-items: start;
  }
  .row .card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 20px 24px;
    min-width: 0;
  }
  th.acct {
    font: 500 14px var(--sans);
    color: var(--ink);
    text-transform: none;
    letter-spacing: 0;
    border-bottom-color: var(--line-soft);
  }
  .sub {
    font-size: 14px;
  }
  .rates {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .rates li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    font-size: 13px;
    color: var(--muted);
  }
  .rate-line {
    color: var(--ink);
  }
  .rates li.editor-block {
    display: block;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  .head .link {
    align-self: center;
  }
  .recent {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .recent li {
    display: flex;
    gap: 16px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line-soft);
    font-size: 14px;
  }
  .recent li:last-child {
    border-bottom: 0;
  }
  .when {
    flex: none;
    width: 104px;
  }
  .what-e {
    flex: 1;
    min-width: 0;
  }
  .holding-list {
    display: none;
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .holding {
    width: 100%;
    min-height: 64px;
    padding: 10px 0;
    border: 0;
    border-top: 1px solid var(--line-soft);
    background: none;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
  .what {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .what .muted {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .worth-cell {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    font-size: 15px;
  }
  .gain {
    font-size: 13px;
    color: var(--muted);
  }
  .editor-block {
    background: var(--surface-2);
    border-radius: 10px;
    padding: 12px;
    margin-bottom: 10px;
  }
  .editor-block .field {
    width: 100%;
  }

  @media (max-width: 720px) {
    .hero,
    .noticed {
      padding: 18px;
    }
    .owned,
    .row .card {
      padding: 16px;
    }
    .value {
      font-size: 34px;
    }
    .row {
      grid-template-columns: minmax(0, 1fr);
    }
    .tabs {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      width: 100%;
    }
    .tabs button {
      justify-content: center;
    }
    .panel > .table-wrap {
      display: none;
    }
    .holding-list {
      display: block;
    }
    .editor-block .price-form .field {
      width: 100%;
    }
  }
</style>
