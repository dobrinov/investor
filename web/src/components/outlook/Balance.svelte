<script lang="ts">
  // The outlook: one verdict on the whole portfolio and what changed since
  // the last one, how each period looks, where new money goes, then each
  // holding and why. Claude's words hold no amounts; every amount here
  // is worked out by the app.
  import { tick } from 'svelte'
  import { date, money, whole } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { savePlan } from '../../lib/investments'
  import { inMonths, kindName, nameOf, pct, period, record, type Outlook, type OutlookState, type Simulation, type Suggestion, type View } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import ExternalLink from '../ExternalLink.svelte'
  import Ahead from './Ahead.svelte'
  import Ask from './Ask.svelte'
  import NextPurchase from './NextPurchase.svelte'
  import Scenarios from './Scenarios.svelte'
  import Steps from './Steps.svelte'

  let { state: s, outlook: o, onsimulate, onopen }: { state: OutlookState; outlook: Outlook; onsimulate: () => void; onopen: (x: Simulation) => void } = $props()
  const base = $derived(app.snapshot?.settings.base_currency ?? 'EUR')
  // The first real change is what people ask about first.
  let chosen = $state<string | null>(null)
  const why = $derived(o.suggestions.find((x) => x.symbol === chosen) ?? o.suggestions.find((x) => x.action !== 'hold') ?? o.suggestions[0])
  let panel = $state<HTMLElement>()
  /** Opens the reasons, which sit below the table, and brings them into view. */
  async function show(symbol: string): Promise<void> {
    chosen = symbol
    await tick()
    panel?.focus({ preventScroll: true })
    panel?.scrollIntoView({ block: 'nearest' })
  }
  const most = $derived(Math.max(...o.suggestions.map((x) => Math.max(x.share_now, x.share_suggested))))
  const amount = (x: Suggestion) => ((x.share_suggested - x.share_now) / 10000) * s.total
  /** Left alone now, but new money goes there. */
  const later = (x: Suggestion) => !!x.symbol && x.action === 'hold' && (x.aim ?? 0) - x.share_now >= 50
  const action = (x: Suggestion) => t(later(x) ? 'ol.nextOnly' : small && x.symbol && x.action !== 'hold' ? (amount(x) > 0 ? 'ol.nextOnly' : 'ol.act.hold') : small && !x.symbol ? 'ol.cash.hold' : x.symbol ? (x.new ? 'ol.act.new' : `ol.act.${x.action}`) : (`ol.cash.${x.action === 'hold' ? 'hold' : x.action === 'buy_more' ? 'more' : 'less'}`) as 'ol.act.hold')
  const last = (list?: { p10: number; p50: number }[]) => list?.[list.length - 1]
  /** The period shown, on the chart and beside each holding. */
  let full = $state(false)
  const view = (x: Suggestion) => (full ? x.long : x.short)
  /** Claude's words, or in older outlooks its strongest reason. */
  const decides = (v: View | undefined) => v && (v.decides || [...v.steps].sort((a, b) => Math.abs(b.points) - Math.abs(a.points))[0]?.why || v.start_why)
  // Changes not worth their costs are left to new money.
  const small = $derived(o.hold_everything && o.suggestions.some((x) => x.action !== 'hold'))
  const today = new Date().toISOString().slice(0, 10)
  const nextDate = $derived(o.dates.find((d) => d.date >= today)?.date)
  const passed = $derived(o.dates.filter((d) => d.date < today).at(-1)?.date)
  const long = $derived(o.long && { now: last(o.long.unchanged)!, then: last(o.long.bands)! })
  const year = $derived(o.year && { now: last(o.year.unchanged)!.p10 - o.year.start, then: last(o.year.bands)!.p10 - o.year.start })
  const signed = (n: number) => `${n < 0 ? '−' : '+'}${whole(Math.abs(n), base)}`

  let added = $state('')
  let planError = $state('')
  async function add(list: Suggestion[]): Promise<void> {
    planError = ''
    const moves = list.filter((x) => x.symbol && x.action !== 'hold')
    const main = s.holdings.find((h) => h.broker)?.broker ?? ''
    const steps = moves
      .sort((a, b) => amount(a) - amount(b))
      .map((x) => ({
        id: '',
        side: amount(x) < 0 ? ('sell' as const) : ('buy' as const),
        broker: s.holdings.find((h) => h.symbol === x.symbol)?.broker || main,
        symbol: x.symbol,
        name: x.name,
        amount: Math.abs(amount(x)).toFixed(2),
        currency: base,
        note: amount(x) > 0 && o.parts > 1 ? t('ol.plan.parts', { n: o.parts }) : '',
        checked: false,
      }))
    if (!steps.length) return
    try {
      const plan = await savePlan({ name: t('ol.plan.name', { date: date(o.made) }), note: o.verdict, steps })
      await record('accepted', { outlook: o.id, symbols: moves.map((x) => x.symbol), plan: plan.id })
      added = moves.map((x) => x.symbol).join(', ')
    } catch (e) {
      planError = e instanceof Error ? e.message : String(e)
    }
  }
</script>

<section class="hero" aria-labelledby="verdict">
  <div class="say">
    <p class="soft">{t('ol.madeOn', { date: date(o.made), years: o.horizon_years })}</p>
    <h2 id="verdict">{small ? t('ol.holdAll') : o.verdict}</h2>
    <p>{#if small}{t('ol.holdAllWhy')}{' '}{/if}{o.reason}</p>
    <p class="soft check">{passed ? t('ol.checkNow', { date: date(passed) }) : nextDate ? t('ol.nextCheck', { date: date(nextDate) }) : ''}</p>
  </div>
  {#if o.changes?.length && o.since}
    <div class="changes">
      <h3>{t('ol.sinceLast', { date: date(o.since) })}</h3>
      <ul>{#each o.changes as c, i (i)}<li><span><strong>{t(`ol.${c.direction}`)}</strong> {c.text}</span></li>{/each}</ul>
    </div>
  {/if}
</section>

<Ahead state={s} outlook={o} bind:long={full} />
<Scenarios outlook={o} long={full} {onopen} />
<NextPurchase state={s} outlook={o} />

<section class="card" aria-labelledby="bal-title">
  <div>
    <h2 id="bal-title">{t('ol.heldOver', { period: full ? period(o.horizon_years * 12) : inMonths(12) })}</h2>
    <p class="muted">{t('ol.heldHint')}{#if small}{' '}{t('ol.holdAllWhy')}{/if}</p>
  </div>
  <div class="table-wrap">
    <table class="rows">
      <thead><tr><th scope="col">{t('pos.holding')}</th><th scope="col">{t('ol.shareCol')}</th><th scope="col">{t('ol.suggestion')}</th><th scope="col">{t('ol.chance')}</th><th scope="col">{t('ol.decides')}</th><th scope="col"><span class="sr-only">{t('ol.why')}</span></th></tr></thead>
      <tbody>
        {#each o.suggestions as x (x.symbol)}
          <tr class:on={why?.symbol === x.symbol}>
            <th scope="row"><strong>{nameOf(x.symbol)}</strong><span class="muted small">{x.symbol ? kindName(x.kind) : ''}{#if x.held_since}<br />{t('ol.since', { date: date(x.held_since) })}{:else if x.new}<br />{t('ol.notHeld')}{/if}</span></th>
            <td>
              <span class="num">{pct(x.share_now, 1)} → <strong>{pct(x.share_suggested, 1)}</strong></span>
              <span class="bars" aria-hidden="true"><i class="now" style="width: {(x.share_now / most) * 100}%"></i><i style="width: {(x.share_suggested / most) * 100}%"></i></span>
              {#if x.aim !== undefined && Math.abs(x.aim - x.share_suggested) >= 50}<span class="small aim">{t('ol.aim', { percent: pct(x.aim) })}</span>{/if}
            </td>
            <td><strong class:sell={!small && amount(x) < 0 && x.symbol && x.action !== 'hold'}>{action(x)}</strong>{#if x.action !== 'hold' && !small}<br /><span class="muted small num">{whole(Math.abs(amount(x)), base)}</span>{/if}</td>
            <td data-label={t('ol.chance')}>{#if view(x)}<strong class="num">{pct(view(x)!.chance)}</strong>{:else}<span class="warn-text">{t('ol.inflation')}</span>{/if}</td>
            <td class="decides" data-label={t('ol.decides')}>{decides(view(x)) ?? ''}</td>
            <td class="right"><button class="btn ghost" aria-pressed={why?.symbol === x.symbol} aria-label={t('ol.whyFor', { name: nameOf(x.symbol) })} onclick={() => show(x.symbol)}>{t('ol.why')}</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  {#if why}
    <section class="why" aria-labelledby="why-title" tabindex="-1" bind:this={panel}>
      <h3 id="why-title">{nameOf(why.symbol)}: {action(why)}</h3>
      <p>{why.why}</p>
      <div class="three">
        {#if why.with_others.length}<div><h4>{t('ol.others')}</h4>{#each why.with_others as w (w.symbol)}<p><strong>{nameOf(w.symbol)}:</strong> {w.why}</p>{/each}</div>{/if}
        {#if why.symbol}<div><h4>{t('ol.costOf')}</h4><p>{why.action === 'hold' || small ? t('ol.costNone') : why.cost === undefined ? t('ol.costUnknown') : t('ol.costAbout', { amount: money((Math.abs(amount(why)) * why.cost) / 10000, base) })}</p></div>{/if}
      </div>
      {#if why.short && why.long}
        <div class="two">
          <Steps view={why.short} findings={o.findings} title={t('ol.next12')} />
          <Steps view={why.long} findings={o.findings} title={period(o.horizon_years * 12)} />
        </div>
      {/if}
      <div class="actions">
        {#key why.symbol}<Ask about="holding:{why.symbol}" label={nameOf(why.symbol)} outlook={o} />{/key}
        {#if why.symbol && why.action !== 'hold' && !small}<button class="btn ghost" onclick={() => add([why])}>{t('ol.plan.one')}</button>{/if}
      </div>
    </section>
  {/if}

  <div class="actions">
    {#if !small && o.suggestions.some((x) => x.symbol && x.action !== 'hold')}<button class="btn" onclick={() => add(o.suggestions)} disabled={o.stale}>{t('ol.plan.all')}</button>{/if}
    <button class="btn ghost" onclick={onsimulate}>{t('ol.asSimulation')}</button>
    <span class="muted small" role="status">{#if added}{t('ol.plan.added', { names: added })}{:else if !small && o.suggestions.some((x) => x.symbol && x.action !== 'hold')}{t('ol.plan.nothing')}{/if}</span>
    {#if added}<button class="btn ghost" onclick={() => (app.view = 'trade')}>{t('pos.move.openTrade')}</button>{/if}
  </div>
  {#if planError}<p class="error" role="alert">{planError}</p>{/if}
  {#if long && year && !o.hold_everything}
    <div>
      <h3>{t('ol.compareMix')}</h3>
      <div class="table-wrap">
        <table class="figures">
          <thead><tr><th scope="col">{t('ol.yourMoney', { amount: whole(s.total, base) })}</th><th scope="col">{t('ol.asIs')}</th><th scope="col">{t('ol.suggested')}</th></tr></thead>
          <tbody>
            <tr><th scope="row">{t('ol.middleIn', { years: o.horizon_years })}</th><td class="num">{whole(long.now.p50, base)}</td><td class="num"><strong>{whole(long.then.p50, base)}</strong></td></tr>
            <tr><th scope="row">{t('ol.poor')}</th><td class="num">{whole(long.now.p10, base)}</td><td class="num"><strong>{whole(long.then.p10, base)}</strong></td></tr>
            <tr><th scope="row">{t('ol.badYear')}</th><td class="num">{signed(year.now)}</td><td class="num"><strong>{signed(year.then)}</strong></td></tr>
          </tbody>
        </table>
      </div>
      <p class="muted small">{t('ol.workedOut', { cost: money(o.year!.costs.total, base) })}</p>
    </div>
  {/if}
  {#if s.left_out.length}<p class="muted small">{t('ol.leftOut', { names: s.left_out.join(', ') })}</p>{/if}
</section>

<div class="two">
  {#each ['warning', 'idea'] as const as kind (kind)}
    {@const list = o.notes.filter((n) => n.kind === kind)}
    {#if list.length}
      <section class="card" aria-labelledby="{kind}-title">
        <h2 id="{kind}-title">{t(kind === 'warning' ? 'ol.warnings' : 'ol.ideas')}</h2>
        <ul>
          {#each list as n (n.id)}
            <li>
              <strong>{n.title}</strong>
              <p>{n.text}</p>
              <p class="muted small">{#if n.symbols.length}{t('ol.concerns', { names: n.symbols.map(nameOf).join(', ') })}{/if} {#each o.findings.filter((f) => n.findings.includes(f.id)) as f (f.id)}<ExternalLink href={f.url} />{' '}{:else}{t('ol.noPage')}{/each}</p>
              <Ask about="note:{n.id}" label={n.title} outlook={o} />
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/each}
</div>

<style>
  .hero {
    background: var(--side);
    color: #fff;
    border-radius: 12px;
    padding: 24px;
    display: flex;
    flex-wrap: wrap;
    gap: 24px 48px;
  }
  .say {
    flex: 3 1 380px;
    min-width: 0;
  }
  .changes {
    flex: 2 1 300px;
    min-width: 0;
  }
  .changes h3 {
    font-size: 15px;
    margin-bottom: 4px;
  }
  .changes li {
    display: block;
    padding: 9px 0;
    border-color: #2a3542;
    color: var(--side-text);
  }
  .changes li:first-child {
    border: 0;
  }
  .changes strong {
    color: #fff;
  }
  .hero p.check {
    margin-top: 12px;
  }
  .hero h2 {
    margin: 8px 0 10px;
    font-size: 26px;
    line-height: 1.25;
    text-wrap: balance;
    max-width: 28ch;
  }
  .hero p {
    margin: 0;
    max-width: 62ch;
  }
  .hero p.soft {
    color: var(--side-text);
    font-size: 13px;
  }
  .figures th,
  .figures td {
    text-align: right;
  }
  .figures th:first-child {
    text-align: left;
  }
  .figures tbody th {
    text-transform: none;
    letter-spacing: 0;
    font-size: 14px;
    font-weight: 400;
    color: var(--ink);
  }
  .decides {
    max-width: 34ch;
    line-height: 1.45;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    font-size: 20px;
  }
  h3 {
    font-size: 17px;
  }
  h4 {
    margin: 0 0 4px;
    font-size: 14px;
  }
  p {
    margin: 0;
    max-width: 78ch;
  }
  .rows th[scope='row'] {
    text-transform: none;
    letter-spacing: 0;
    font-size: 14px;
    color: var(--ink);
    border-bottom-color: var(--line-soft);
  }
  .rows th[scope='row'] strong {
    display: block;
  }
  /* The hidden heading is placed inside its cell, or it widens the page. */
  .rows th {
    position: relative;
  }
  .rows td,
  .rows th {
    vertical-align: top;
  }
  .rows tr.on > * {
    background: var(--accent-soft);
  }
  /* On a phone each holding is a card, so nothing is scrolled out of sight. */
  @media (max-width: 640px) {
    .rows,
    .rows tbody {
      display: block;
    }
    .rows thead {
      display: none;
    }
    .rows tr {
      display: grid;
      grid-template-columns: 1fr 1fr;
      padding: 10px 0;
      border-bottom: 1px solid var(--line);
    }
    .rows td,
    .rows th[scope='row'] {
      border: 0;
      padding: 6px 8px;
      text-align: left;
    }
    .rows td[data-label]::before {
      content: attr(data-label);
      display: block;
      font-size: 13px;
      color: var(--muted);
    }
    .rows th[scope='row'],
    .rows td.decides,
    .rows td.right {
      grid-column: 1 / -1;
    }
  }
  .bars {
    display: block;
    margin-top: 6px;
    width: 150px;
    max-width: 100%;
  }
  .bars i {
    display: block;
    height: 6px;
    min-width: 2px;
    margin-top: 3px;
    border-radius: 3px;
    background: var(--accent);
  }
  .bars i.now {
    background: var(--field);
  }
  .aim {
    display: block;
    margin-top: 6px;
    color: var(--ink-2);
  }
  .sell,
  .warn-text {
    color: var(--warn);
  }
  .why {
    scroll-margin: 80px;
    outline: none;
    padding: 18px;
    border-radius: 10px;
    background: var(--surface-2);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .two,
  .three {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
    gap: 20px 32px;
    align-items: start;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .actions :global(.ask:has(.panel)) {
    flex-basis: 100%;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    padding: 14px 0;
    border-top: 1px solid var(--line-soft);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .small {
    font-size: 13px;
  }
</style>
