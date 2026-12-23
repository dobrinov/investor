<script lang="ts">
  // Conditions: where the money sits against economic conditions, how the
  // mix does if they change, and moves that would lean it the right way.
  // The core does every figure; Claude only reads today's conditions from
  // public pages, and the person accepts the reading before it is saved.
  import ExternalLink from './ExternalLink.svelte'
  import PriceChanges from './PriceChanges.svelte'
  import { canRead, FORCES, readMarkets, type Force, type MarketReading } from '../lib/claude'
  import { date, money } from '../lib/format'
  import { i18n, t } from '../lib/i18n.svelte'
  import { savePlan } from '../lib/investments'
  import { analyse, byFamily, familyOf, fitWord, REGIME_IDS, type Move, type PositionedHolding } from '../lib/positioning'
  import { app } from '../lib/state.svelte'

  let { onsimulate }: { onsimulate: (shares: Record<string, number>) => void } = $props()
  let regime = $state('now')
  let share = $state(5)
  const base = $derived(app.snapshot?.settings.base_currency ?? 'EUR')
  const a = $derived.by(() => {
    void app.snapshot
    return analyse(regime, share)
  })
  const reading = $derived(a?.reading ?? null)

  // --- The mix by type, and trying changes to it ---
  const groups = $derived(
    byFamily(a?.holdings ?? [], (h) => familyOf(h.kind)).map((g) => ({
      ...g,
      value: g.items.reduce((sum, h) => sum + h.value, 0),
      share: g.items.reduce((sum, h) => sum + h.share, 0),
    })),
  )
  const family = (symbol: string) => familyOf(a?.holdings.find((h) => h.symbol === symbol)?.kind ?? '')
  let trying = $state(false)
  let tries = $state<Record<string, number>>({})
  const changed = $derived(Object.fromEntries((a?.holdings ?? []).filter((h) => h.symbol && tries[h.symbol]).map((h) => [h.symbol, tries[h.symbol]])))
  const tried = $derived.by(() => {
    void app.snapshot
    return trying && Object.keys(changed).length ? (analyse(regime, share, changed)?.tried ?? null) : null
  })
  const after = $derived(new Map(tried?.holdings.map((h) => [h.symbol, h]) ?? []))
  const shareAfter = (items: PositionedHolding[]) => items.reduce((sum, h) => sum + (after.get(h.symbol)?.share ?? 0), 0)
  const fitAfter = (id: string) => tried?.regimes.find((r) => r.id === id)?.fit
  /** More (or less) of a holding; never less than none of it. */
  function change(h: PositionedHolding, amount: number): void {
    tries[h.symbol] = Number.isFinite(amount) ? Math.max(-h.value, Math.round(amount * 100) / 100) : 0
  }
  function stopTrying(): void {
    trying = false
    tries = {}
  }

  const kindName = (k: string) => t(`pos.kind.${k}` as 'pos.kind.cash')
  const regimeName = (id: string) => (id === 'now' ? t('pos.now') : t(`pos.regime.${id}` as 'pos.regime.goldilocks'))
  const word = (v: number) => t(`pos.fit.${fitWord(v)}` as 'pos.fit.good')
  const signed = (v: number) => `${v >= 0 ? '+' : '−'}${Math.abs(v).toFixed(2)}`
  /** A share to one decimal, so a small change still shows. */
  const part = (v: number) => `${new Intl.NumberFormat(i18n.lang, { maximumFractionDigits: 1 }).format(v)}%`
  const tone = (v: number) => (v > 1 ? 'good' : v < -1 ? 'bad' : 'flat')
  const capital = (s: string) => s.charAt(0).toLocaleUpperCase() + s.slice(1)
  function level(v: number, f: Force): string {
    if (Math.abs(v) < 0.25) return capital(t('pos.level.neutral'))
    const w = t(`pos.force.${f}.${v > 0 ? 'high' : 'low'}` as 'pos.force.growth.high')
    return capital(Math.abs(v) > 1.3 ? t('pos.level.strongly', { word: w }) : w)
  }

  // --- The map: growth across, inflation up ---
  const X = (v: number) => 24 + ((v + 2) / 4) * 352
  const Y = (v: number) => 280 - ((v + 2) / 4) * 260
  const best = $derived(a?.regimes.find((r) => r.id === a.best))

  // --- Reading today's conditions ---
  let reading_busy = $state(false)
  let readError = $state('')
  let proposal = $state<MarketReading | null>(null)
  let byHand = $state<number[] | null>(null)

  const current = (): Record<Force, number> | undefined => (reading ? (Object.fromEntries(FORCES.map((f, i) => [f, reading.levels[i]])) as Record<Force, number>) : undefined)

  async function askClaude(): Promise<void> {
    reading_busy = true
    readError = ''
    try {
      proposal = await readMarkets(current())
    } catch (e) {
      readError = e instanceof Error ? e.message : String(e)
    } finally {
      reading_busy = false
    }
  }

  const changes = $derived(
    proposal
      ? FORCES.map((f, i) => ({ force: f, from: reading ? reading.levels[i] : null, to: proposal!.levels[f], note: proposal!.notes.find((n) => n.force === f) }))
      : [],
  )

  async function save(levels: Record<Force, number>, by: 'claude' | 'hand', notes: MarketReading['notes'] = []): Promise<void> {
    try {
      await app.assistantCall('set_market_reading', { levels, by, notes })
      proposal = null
      byHand = null
      regime = 'now'
    } catch (e) {
      readError = e instanceof Error ? e.message : String(e)
    }
  }

  function saveByHand(): void {
    if (byHand) void save(Object.fromEntries(FORCES.map((f, i) => [f, byHand![i]])) as Record<Force, number>, 'hand')
  }

  // --- Holdings ---
  async function setKind(symbol: string, kind: string): Promise<void> {
    await app.assistantCall('set_holding_kind', kind ? { symbol, kind } : { symbol })
  }

  // --- Moves into the plan ---
  let added = $state<Record<string, boolean>>({})
  let tickers = $state<Record<string, string>>({})
  let planError = $state('')
  const keyOf = (m: Move) => `${m.kind}:${m.sell.symbol}:${m.buy.kind}:${m.amount}`
  const sellName = (m: Move) => (m.sell.kind === 'cash' ? t('pos.cash') : m.sell.name || m.sell.symbol)
  const sellLabel = (m: Move) => (m.sell.kind === 'cash' ? t('pos.cash') : m.sell.symbol)
  const buyLabel = (m: Move) => m.buy.symbol ?? kindName(m.buy.kind)
  function title(m: Move): string {
    return m.kind === 'lean' ? t('pos.move.leanTitle', { from: sellLabel(m), to: buyLabel(m) }) : t('pos.move.coverTitle', { to: buyLabel(m), regime: regimeName(m.fit_weakest.regime) })
  }

  async function addToPlan(m: Move): Promise<void> {
    planError = ''
    const key = keyOf(m)
    const symbol = (m.buy.symbol ?? tickers[key] ?? '').trim().toUpperCase()
    if (!symbol) {
      planError = t('pos.move.needTicker')
      return
    }
    const amount = String(m.amount)
    const steps = [
      ...(m.sell.kind === 'cash' ? [] : [{ id: '', side: 'sell' as const, broker: m.sell.broker, symbol: m.sell.symbol, amount, currency: base, note: '', checked: false }]),
      { id: '', side: 'buy' as const, broker: m.buy.broker, symbol, amount, currency: base, note: m.buy.symbol ? '' : kindName(m.buy.kind), checked: false },
    ]
    try {
      await savePlan({ name: title(m), note: t('pos.move.planNote', { regime: regimeName(a?.regime ?? 'now') }), steps })
      added[key] = true
    } catch (e) {
      planError = e instanceof Error ? e.message : String(e)
    }
  }
</script>

{#if a}
  <section class="card" aria-labelledby="cond-title">
    <div class="row-head">
      <h2 id="cond-title">{t('pos.conditions')}</h2>
      <span class="muted small">{t('pos.conditionsHint')}</span>
    </div>
    <div class="chips" role="group" aria-label={t('pos.conditions')}>
      {#each ['now', ...REGIME_IDS] as id (id)}
        <button class="chip" class:now={id === 'now'} aria-pressed={regime === id} onclick={() => (regime = id)}>{regimeName(id)}</button>
      {/each}
    </div>
    <p class="muted small">{regime === 'now' ? (reading ? t('pos.nowFrom', { date: date(reading.date) }) : t('pos.noReadingShort')) : t(`pos.about.${regime}` as 'pos.about.goldilocks')}</p>

    {#if proposal}
      <div class="box blue">
        <div class="row-head"><strong>{t('pos.proposalTitle', { date: date(proposal.date) })}</strong><span class="muted small">{t('pos.proposalNote')}</span></div>
        <div class="table-wrap">
          <table>
            <tbody>
              {#each changes as c (c.force)}
                <tr class:same={c.from === c.to}>
                  <th scope="row">{t(`pos.force.${c.force}` as 'pos.force.growth')}</th>
                  <td>{c.from === null ? '—' : level(c.from, c.force)} → <strong>{level(c.to, c.force)}</strong> <span class="muted num">({c.to > 0 ? '+' : ''}{c.to})</span></td>
                  <td class="why">{c.note?.why ?? ''} {#if c.note?.source}<ExternalLink href={c.note.source} />{/if}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <div class="actions">
          <button class="btn" onclick={() => save(proposal!.levels, 'claude', proposal!.notes)}>{t('pos.accept')}</button>
          <button class="btn ghost" onclick={() => (proposal = null)}>{t('pos.keepOld')}</button>
        </div>
        <p class="muted small">{t('pos.private')}</p>
      </div>
    {:else if byHand}
      <div class="box">
        <strong>{t('pos.byHandTitle')}</strong>
        {#each FORCES as f, i (f)}
          <label class="slider">
            <span>{t(`pos.force.${f}` as 'pos.force.growth')}</span>
            <input type="range" min="-2" max="2" step="0.1" bind:value={byHand[i]} />
            <output>{level(byHand[i], f)}</output>
          </label>
        {/each}
        <div class="actions">
          <button class="btn" onclick={saveByHand}>{t('pos.saveReading')}</button>
          <button class="btn ghost" onclick={() => (byHand = null)}>{t('common.cancel')}</button>
        </div>
      </div>
    {:else}
      <div class="box" class:warn={!reading || reading.stale}>
        <span>
          {#if !reading}
            <strong>{t('pos.noReading')}</strong> {t('pos.noReadingWhy')}
          {:else if reading.stale}
            <strong>{t('pos.staleTitle', { date: date(reading.date), days: reading.age_days })}</strong> {t('pos.staleWhy')}
          {:else}
            {reading.by === 'claude' ? t('pos.readByClaude', { date: date(reading.date), count: reading.notes.filter((n) => n.source).length }) : t('pos.readByHand', { date: date(reading.date) })}
            {t('pos.askAgain', { days: a.stale_after_days })}
          {/if}
        </span>
        <span class="actions">
          {#if canRead()}<button class="btn" class:ghost={reading && !reading.stale} onclick={askClaude} disabled={reading_busy}>{reading_busy ? t('pos.reading') : reading && !reading.stale ? t('pos.checkAgain') : t('pos.updateWithClaude')}</button>{/if}
          <button class="btn ghost" onclick={() => (byHand = reading ? [...reading.levels] : [0, 0, 0, 0, 0, 0])}>{t('pos.setByHand')}</button>
        </span>
      </div>
      {#if !canRead()}<p class="muted small">{t('pos.claudeHow')}</p>{/if}
      {#if reading?.notes.length}
        <details>
          <summary>{t('pos.whyReading')}</summary>
          <ul class="notes">
            {#each reading.notes as n (n.force)}
              <li><strong>{t(`pos.force.${n.force}` as 'pos.force.growth')}:</strong> {n.why} {#if n.source}<ExternalLink href={n.source} />{/if}</li>
            {/each}
          </ul>
        </details>
      {/if}
    {/if}
    {#if readError}<p class="error" role="alert">{readError}</p>{/if}
  </section>

  {#if a.total <= 0}
    <section class="card"><p class="muted">{t('pos.empty')}</p></section>
  {:else}
    <div class="two">
      <section class="card" aria-labelledby="where-title">
        <h2 id="where-title">{t('pos.where')}</h2>
        <svg viewBox="0 0 400 300" role="img" aria-label={t('pos.mapLabel', { regime: regimeName(regime), best: best ? regimeName(best.id) : '' })}>
          <rect x="0" y="0" width="400" height="300" rx="8" class="map-bg" />
          <rect x="24" y="20" width="176" height="130" class="map-hot" />
          <line x1="200" y1="20" x2="200" y2="280" class="axis" />
          <line x1="24" y1="150" x2="376" y2="150" class="axis" />
          {#each a.regimes as r (r.id)}<circle cx={X(r.levels[0])} cy={Y(r.levels[1])} r="4" class="dot" />{/each}
          {#if best}<circle cx={X(best.levels[0])} cy={Y(best.levels[1])} r="9" class="sweet" />{/if}
          <circle cx={X(a.levels[0])} cy={Y(a.levels[1])} r="15" class="here-halo" />
          <circle cx={X(a.levels[0])} cy={Y(a.levels[1])} r="8" class="here" />
          <text x="112" y="42" text-anchor="middle" class="q">{t('pos.regime.stagflation')}</text>
          <text x="288" y="42" text-anchor="middle" class="q">{t('pos.regime.boom')}</text>
          <text x="112" y="270" text-anchor="middle" class="q">{t('pos.regime.recession')}</text>
          <text x="288" y="270" text-anchor="middle" class="q">{t('pos.regime.goldilocks')}</text>
          <text x="372" y="144" text-anchor="end" class="ax">{t('pos.map.faster')} →</text>
          <text x="206" y="62" class="ax">↑ {t('pos.map.inflation')}</text>
        </svg>
        <div class="legend muted small">
          <span><i class="lg-here"></i>{t('pos.legendHere', { regime: regimeName(regime) })}</span>
          {#if best}<span><i class="lg-sweet"></i>{t('pos.legendBest', { regime: regimeName(best.id) })}</span>{/if}
        </div>
        <dl class="forces">
          {#each FORCES as f, i (f)}
            <div><dt>{t(`pos.force.${f}` as 'pos.force.growth')}</dt><dd>{level(a.levels[i], f)}</dd></div>
          {/each}
        </dl>
      </section>

      <section class="card" aria-labelledby="mix-title">
        <div class="row-head">
          <h2 id="mix-title">{t('pos.mix')}</h2>
          <span class="muted num small">{money(a.total, base)}</span>
        </div>
        <div class="actions">
          {#if trying}
            <button class="btn ghost" onclick={() => (tries = {})} disabled={!tried}>{t('pos.try.reset')}</button>
            <button class="btn ghost" onclick={stopTrying}>{t('pos.try.stop')}</button>
          {:else if a.holdings.some((h) => h.symbol)}
            <button class="btn ghost" onclick={() => (trying = true)}>{t('pos.try.start')}</button>
          {/if}
        </div>
        {#if trying}<p class="muted small">{t('pos.try.hint')}</p>{/if}
        <p class="fit"><span class="big {tone(a.fit)}">{word(a.fit)}</span> <span class="muted">{t('pos.fitFor', { regime: regimeName(regime) })} · <span class="num">{signed(a.fit)}</span></span></p>
        {#if tried}
          <p class="after" role="status">
            <strong>{t('pos.try.after')}:</strong> <span class={tone(tried.fit)}>{word(tried.fit)}</span>
            <span class="num">{signed(a.fit)} → <strong class={tried.fit > a.fit ? 'good' : tried.fit < a.fit ? 'bad' : 'flat'}>{signed(tried.fit)}</strong></span>
            {#if tried.from_cash > 0}<span class="muted small">{t('pos.try.fromCash', { amount: money(tried.from_cash, base) })}</span>{:else if tried.from_cash < 0}<span class="muted small">{t('pos.try.toCash', { amount: money(-tried.from_cash, base) })}</span>{/if}
            {#if tried.from_bank > 0}<span class="muted small">{t('pos.try.fromBank', { amount: money(tried.from_bank, base) })}</span>{/if}
            {#if tried.new_money > 0}<span class="small warn-text">{t('pos.try.newMoney', { amount: money(tried.new_money, base) })}</span>
            {:else if tried.from_bank <= 0}<button class="btn ghost" onclick={() => onsimulate(Object.fromEntries(tried!.holdings.map((h) => [h.symbol, h.value])))}>{t('ol.asSimulation')}</button>{/if}
          </p>
        {/if}
        <div class="table-wrap">
          <table class="holdings" class:trying>
            <thead><tr><th>{t('pos.holding')}</th><th>{trying ? t('pos.try.change') : t('pos.countsAs')}</th><th class="right">{t('pos.share')}</th>{#if !trying}<th class="bar-col">{t('pos.hurtsHelps')}</th>{/if}</tr></thead>
            {#each groups as g (g.family)}
            <tbody>
              <tr class="group">
                <th scope="row">{t(`map.family.${g.family}`)}</th>
                <td class="num">{money(g.value, base)}</td>
                <td class="right num">{#if tried}{part(g.share)} <span class="to">→ {part(shareAfter(g.items))}</span>{:else}{Math.round(g.share)}%{/if}</td>
                {#if !trying}<td></td>{/if}
              </tr>
              {#each g.items as h (h.symbol || 'cash')}
                {@const d = trying ? (changed[h.symbol] ?? 0) : 0}
                {@const w = Math.min(50, (Math.abs(h.fit) / 4.5) * 50)}
                <tr class:up={d > 0} class:down={d < 0}>
                  <td class="who">{#if h.kind === 'cash' && !h.symbol}<strong>{t('pos.cash')}</strong>{:else}<strong>{h.symbol}</strong>{#if h.name}<span class="muted small name" title={h.name}>{h.name}</span>{/if}{/if}</td>
                  <td>
                    {#if trying && h.symbol}
                      <span class="try">
                        <button class="step" aria-label={t('pos.try.less', { symbol: h.symbol })} disabled={d <= -h.value} onclick={() => change(h, d - a.step)}>−</button>
                        <input class="input num" type="number" step={a.step} min={-h.value} aria-label={t('pos.try.amount', { symbol: h.symbol, currency: base })} value={d} onchange={(e) => { const el = e.target as HTMLInputElement; change(h, el.valueAsNumber); el.value = String(tries[h.symbol]) }} />
                        <button class="step" aria-label={t('pos.try.more', { symbol: h.symbol })} onclick={() => change(h, d + a.step)}>+</button>
                      </span>
                      {#if d}<span class="delta small">{d > 0 ? '▲' : '▼'} {t(d > 0 ? 'pos.try.up' : 'pos.try.down', { amount: money(Math.abs(d), base) })}</span>{/if}
                    {:else if h.kind === 'cash' && !h.symbol}{kindName('cash')}{:else}
                      <select class="kind" aria-label={t('pos.countsAsFor', { symbol: h.symbol })} value={h.kind} onchange={(e) => setKind(h.symbol, (e.target as HTMLSelectElement).value)}>
                        {#each a.kinds as k (k)}<option value={k}>{kindName(k)}</option>{/each}
                      </select>
                      {#if h.guessed}<span class="muted small">{t('pos.guessed')}</span>{/if}
                    {/if}
                  </td>
                  <td class="right num">{#if tried}{part(h.share)} <span class="to">→ <strong>{part(after.get(h.symbol)?.share ?? 0)}</strong></span>{:else}{Math.round(h.share)}%{/if}</td>
                  {#if !trying}<td class="bar-col"><span class="track"><span class="fill {h.fit >= 0 ? 'up' : 'down'}" style="left: {h.fit >= 0 ? 50 : 50 - w}%; width: {w}%"></span></span><span class="word {tone(h.fit)}">{word(h.fit)}</span></td>{/if}
                </tr>
              {/each}
            </tbody>
            {/each}
          </table>
        </div>
        {#if a.unclassified.length}
          <div class="box warn">
            <span>{t('pos.unclassified')}</span>
            {#each a.unclassified as u (u.symbol)}
              <label class="pick">
                <span><strong>{u.symbol}</strong> <span class="muted small">{u.name}</span></span>
                <select onchange={(e) => setKind(u.symbol, (e.target as HTMLSelectElement).value)}>
                  <option value="">{t('pos.pickKind')}</option>
                  {#each a.kinds as k (k)}<option value={k}>{kindName(k)}</option>{/each}
                </select>
              </label>
            {/each}
          </div>
        {/if}
        {#if a.left_out.length}<p class="muted small">{t('pos.leftOut', { names: a.left_out.map((p) => p.name).join(', ') })}</p>{/if}
        {#if a.bank > 0}<p class="muted small">{t('pos.bankApart', { amount: money(a.bank, base) })}</p>{/if}
      </section>
    </div>

    <PriceChanges {family} />

    <section class="card" aria-labelledby="heat-title">
      <div class="row-head">
        <h2 id="heat-title">{t('pos.ifChange')}</h2>
        <span class="muted small">{t('pos.ifChangeHint')}</span>
      </div>
      <div class="heat">
        {#each a.regimes as r (r.id)}
          <button class="cell {tone(r.fit)}" class:on={regime === r.id} aria-pressed={regime === r.id} onclick={() => (regime = r.id)}>
            <span class="small">{regimeName(r.id)}</span>
            <strong>{word(r.fit)}</strong>
            {#if tried}<span class="small num">{signed(r.fit)} → {signed(fitAfter(r.id) ?? r.fit)}</span>{/if}
          </button>
        {/each}
      </div>
      <p class="muted small">{t('pos.weakest', { regime: regimeName(a.weakest) })}{#if tried && tried.weakest !== a.weakest} {t('pos.try.after')}: {regimeName(tried.weakest)}.{/if}</p>
    </section>

    <section aria-labelledby="moves-title" class="moves-section">
      <div class="row-head">
        <div>
          <h2 id="moves-title" class="moves-h">{t('pos.lean')}</h2>
          <p class="muted">{t('pos.leanHint')}</p>
        </div>
        <label class="share">
          {t('pos.moveSize')}
          <select bind:value={share}>
            {#each [2, 5, 10, 20] as p (p)}<option value={p}>{p}%</option>{/each}
          </select>
        </label>
      </div>
      {#if a.moves.length === 0}
        <p class="card muted">{t('pos.noMoves')}</p>
      {:else}
        <div class="moves">
          {#each a.moves as m (keyOf(m))}
            {@const key = keyOf(m)}
            <article class="card move">
              <span class="tag">{m.kind === 'lean' ? t('pos.move.lean', { regime: regimeName(regime) }) : t('pos.move.cover')}</span>
              <h3>{title(m)}</h3>
              <p class="muted small">{m.kind === 'lean' ? t('pos.move.leanWhy', { from: sellName(m), to: kindName(m.buy.kind) }) : t('pos.move.coverWhy', { regime: regimeName(m.fit_weakest.regime), to: kindName(m.buy.kind), from: sellName(m) })}</p>
              <ol class="legs">
                <li class="sell">
                  <span class="side">{m.sell.kind === 'cash' ? t('pos.move.use') : t('pos.move.sell')}</span>
                  <span>{sellName(m)}{#if m.sell.broker}<br /><span class="muted small">{m.sell.broker}</span>{/if}</span>
                  <span class="num">{money(m.amount, base)}</span>
                </li>
                <li class="buy">
                  <span class="side">{t('pos.move.buy')}</span>
                  <span>
                    {#if m.buy.symbol}{m.buy.symbol}{#if m.buy.name}<br /><span class="muted small">{m.buy.name}</span>{/if}
                    {:else}
                      {kindName(m.buy.kind)}<br /><span class="muted small">{t(`pos.how.${m.buy.kind}` as 'pos.how.gold')}</span>
                      {#if !added[key]}<input class="input ticker" placeholder={t('pos.move.tickerPlaceholder')} aria-label={t('pos.move.ticker')} bind:value={tickers[key]} />{/if}
                    {/if}
                  </span>
                  <span class="num">{money(m.amount, base)}</span>
                </li>
              </ol>
              <dl class="effect">
                <div><dt>{t('pos.move.fitNow', { regime: regimeName(regime) })}</dt><dd class="num">{signed(m.fit_now.before)} → <span class={m.fit_now.after >= m.fit_now.before ? 'good' : 'bad'}>{signed(m.fit_now.after)}</span></dd></div>
                <div><dt>{t('pos.move.fitWeakest', { regime: regimeName(m.fit_weakest.regime) })}</dt><dd class="num">{signed(m.fit_weakest.before)} → <span class={m.fit_weakest.after >= m.fit_weakest.before ? 'good' : 'bad'}>{signed(m.fit_weakest.after)}</span></dd></div>
              </dl>
              {#if m.sell.kind !== 'cash'}<p class="muted small">{t('pos.move.tax')}</p>{/if}
              <div class="actions">
                {#if added[key]}
                  <span class="good">✓ {t('pos.move.added')}</span>
                  <button class="btn ghost" onclick={() => (app.view = 'trade')}>{t('pos.move.openTrade')}</button>
                {:else}
                  <button class="btn" onclick={() => addToPlan(m)}>{t('pos.move.add')}</button>
                  <span class="muted small">{t('pos.move.youPlace')}</span>
                {/if}
              </div>
            </article>
          {/each}
        </div>
        {#if planError}<p class="error" role="alert">{planError}</p>{/if}
      {/if}
    </section>

    <details class="card how">
      <summary>{t('pos.howTitle')}</summary>
      <p class="muted">{t('pos.how1')}</p>
      <p class="muted">{t('pos.how2')}</p>
    </details>
  {/if}
{/if}

<style>
  h2 {
    font-size: 16px;
    margin: 0;
  }
  section.card,
  .how {
    margin-bottom: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .row-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 8px;
  }
  .small {
    font-size: 13px;
  }
  p {
    margin: 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chip {
    min-height: 40px;
    padding: 0 14px;
    border-radius: 20px;
    border: 1px solid var(--field);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-size: 14px;
    cursor: pointer;
  }
  .chip.now {
    border-color: var(--accent);
  }
  .chip[aria-pressed='true'] {
    background: var(--ink);
    color: var(--surface);
    border-color: var(--ink);
  }
  .box {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface);
  }
  .box.warn {
    background: var(--warn-soft);
    border-color: var(--warn-line);
    color: var(--warn-ink);
  }
  .box.blue {
    background: var(--accent-soft);
    border-color: var(--accent-tint);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  tr.same td {
    color: var(--muted);
  }
  .why {
    white-space: normal;
    color: var(--muted);
  }
  .slider {
    display: grid;
    grid-template-columns: minmax(0, 12em) minmax(0, 1fr) minmax(0, 9em);
    gap: 10px;
    align-items: center;
    font-size: 14px;
  }
  .slider input {
    width: 100%;
    min-height: 32px;
  }
  .slider output {
    color: var(--muted);
    font-size: 13px;
  }
  .notes {
    margin: 8px 0 0;
    padding-left: 1.1em;
    font-size: 14px;
  }
  .notes li {
    margin: 4px 0;
  }
  summary {
    cursor: pointer;
    font-weight: 500;
    min-height: 32px;
    display: flex;
    align-items: center;
  }
  .two {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr));
    gap: 20px;
    margin-bottom: 20px;
    align-items: start;
  }
  .two section.card {
    margin-bottom: 0;
  }
  svg {
    width: 100%;
    height: auto;
    display: block;
  }
  .map-bg {
    fill: var(--ground);
  }
  .map-hot {
    fill: var(--warn-tint);
  }
  .axis {
    stroke: var(--line);
    stroke-width: 1.5;
  }
  .q {
    font-size: 13px;
    font-weight: 600;
    fill: var(--ink);
    paint-order: stroke;
    stroke: var(--ground);
    stroke-width: 4px;
    stroke-linejoin: round;
  }
  .ax {
    font-size: 11px;
    fill: var(--muted);
  }
  .dot {
    fill: var(--muted);
    opacity: 0.6;
  }
  .sweet {
    fill: none;
    stroke: var(--gain);
    stroke-width: 2.5;
    stroke-dasharray: 4 3;
  }
  .here-halo {
    fill: var(--accent);
    opacity: 0.18;
  }
  .here {
    fill: var(--accent);
    stroke: var(--surface);
    stroke-width: 3;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
  }
  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .legend i {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    display: inline-block;
  }
  .lg-here {
    background: var(--accent);
  }
  .lg-sweet {
    border: 2px dashed var(--gain);
  }
  .forces {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 10px 18px;
    margin: 0;
    padding-top: 12px;
    border-top: 1px solid var(--line-soft);
  }
  .forces dt {
    font-size: 12px;
    color: var(--muted);
  }
  .forces dd {
    margin: 0;
    font-weight: 500;
  }
  .fit {
    display: flex;
    align-items: baseline;
    gap: 10px;
    flex-wrap: wrap;
  }
  .big {
    font-size: 28px;
    font-weight: 600;
    line-height: 1;
  }
  .good {
    color: var(--gain);
  }
  .bad {
    color: var(--warn);
  }
  .flat {
    color: var(--muted);
  }
  .holdings td {
    vertical-align: middle;
  }
  .who {
    max-width: 11em;
  }
  .holdings th,
  .holdings td {
    padding-left: 6px;
    padding-right: 6px;
  }
  .group th,
  .group td {
    background: var(--ground);
    color: var(--ink);
    font-weight: 600;
    font-size: 14px;
  }
  tr.up td {
    background: var(--accent-soft);
  }
  tr.down td {
    background: var(--warn-soft);
  }
  .try {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .try .input {
    width: 6.5em;
    min-height: 32px;
    padding: 4px 6px;
    text-align: right;
  }
  .to {
    display: block;
    white-space: nowrap;
  }
  @media (max-width: 480px) {
    .trying .delta {
      max-width: 11em;
      white-space: normal;
    }
    .trying .who {
      max-width: 5.5em;
    }
    .trying .try .input {
      width: 4.6em;
    }
  }
  .step {
    width: 32px;
    height: 32px;
    border-radius: 6px;
    border: 1px solid var(--field);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    cursor: pointer;
  }
  .step:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .delta {
    display: block;
    margin-top: 2px;
  }
  .up .delta {
    color: var(--accent);
  }
  .down .delta,
  .warn-text {
    color: var(--warn-ink);
  }
  .after {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 10px;
  }
  .word {
    display: block;
    text-align: center;
    font-size: 12px;
    margin-top: 2px;
  }
  .who .name {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kind {
    font: inherit;
    font-size: 13px;
    padding: 4px 6px;
    border-radius: 6px;
    border: 1px solid var(--field);
    background: var(--surface);
    color: var(--ink);
    max-width: 10em;
  }
  .bar-col {
    width: 24%;
    min-width: 80px;
  }
  .track {
    position: relative;
    display: block;
    height: 12px;
    background: linear-gradient(var(--line), var(--line)) center / 1px 100% no-repeat;
  }
  .fill {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: 3px;
  }
  .fill.up {
    background: var(--gain);
  }
  .fill.down {
    background: var(--warn);
  }
  .pick {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    color: var(--ink);
  }
  .heat {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(118px, 1fr));
    gap: 8px;
  }
  .cell {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    text-align: left;
    padding: 10px 12px;
    min-height: 72px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--ground);
    font: inherit;
    cursor: pointer;
  }
  .cell.good {
    background: color-mix(in srgb, var(--gain) 12%, var(--surface));
  }
  .cell.bad {
    background: var(--warn-tint);
  }
  .cell.on {
    outline: 2px solid var(--ink);
    outline-offset: -1px;
  }
  .moves-section {
    margin-bottom: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .moves-h {
    font-size: 20px;
    margin-bottom: 4px;
  }
  .share {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }
  .share select {
    font: inherit;
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid var(--field);
    background: var(--surface);
    color: var(--ink);
  }
  .moves {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 18px;
  }
  .move {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .move h3 {
    margin: 0;
    font-size: 17px;
  }
  .tag {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--accent);
  }
  .legs {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .legs li {
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 8px;
    line-height: 1.3;
  }
  .legs .sell {
    background: var(--warn-soft);
  }
  .legs .buy {
    background: var(--accent-soft);
  }
  .side {
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
  }
  .sell .side {
    color: var(--warn);
  }
  .buy .side {
    color: var(--accent);
  }
  .ticker {
    margin-top: 6px;
    width: 100%;
    box-sizing: border-box;
  }
  .effect {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
    margin: 0;
    padding-top: 12px;
    border-top: 1px solid var(--line-soft);
  }
  .effect dt {
    font-size: 12px;
    color: var(--muted);
  }
  .effect dd {
    margin: 0;
    font-weight: 500;
  }
  .how p {
    max-width: 76ch;
    font-size: 14px;
  }
</style>
