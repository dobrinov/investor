<script lang="ts">
  // Investment plans the CFO proposed, side by side: one chart of what each
  // could grow to, the key figures in a table, and a card per plan whose
  // trades can be adjusted before choosing it. Every change is simulated
  // again with the same market futures, so the options stay comparable.
  import Figure from './Figure.svelte'
  import Ticker from './Ticker.svelte'
  import { i18n } from '../lib/i18n.svelte'
  import { t } from '../lib/i18n.svelte'
  import { money as exact } from '../lib/format'
  import { savePlan } from '../lib/investments'
  import { compare, split, toBase, type Comparison, type OptionStep, type Options, type PlanOption } from '../lib/options'
  import { app } from '../lib/state.svelte'
  import type { Figure as Chart } from '../lib/figure'

  let { block, onchosen }: { block: Options; onchosen: (text: string) => void } = $props()

  const s = $derived(app.snapshot!)
  const base = $derived(s.settings.base_currency)
  const today = new Date().toISOString().slice(0, 10)

  // A working copy: the CFO's proposal stays as it was in the answer.
  // svelte-ignore state_referenced_locally
  let plans = $state<PlanOption[]>(structuredClone($state.snapshot(block.options)))
  // svelte-ignore state_referenced_locally
  let years = $state(block.years)
  let adjusting = $state<number | null>(null)
  let parts = $state(6)
  let edited = $state<boolean[]>([])
  let chosen = $state<number | null>(null)
  let error = $state('')
  let result = $state<Comparison | null>(null)
  let busy = $state(false)

  // Simulate again shortly after the last change.
  let timer: ReturnType<typeof setTimeout> | undefined
  $effect(() => {
    const input = { years, options: $state.snapshot(plans) as PlanOption[] }
    const snap = s
    clearTimeout(timer)
    busy = true
    timer = setTimeout(() => {
      compare(snap, input)
        .then((r) => ((result = r), (error = '')))
        .catch((e) => (error = e instanceof Error ? e.message : String(e)))
        .finally(() => (busy = false))
    }, 250)
    return () => clearTimeout(timer)
  })

  const last = $derived(result ? result.baseline.years.length - 1 : 0)
  const chart = $derived<Chart | null>(
    result && {
      type: 'line',
      title: t('options.chart'),
      unit: base,
      labels: result.baseline.years.map(String),
      // Next to a whole portfolio the plans' lines would lie on top of each
      // other: each is drawn as what it adds to doing nothing.
      series: [{ name: t('options.none'), values: result.baseline.middle.map(() => 0) }, ...result.options.map((r, i) => ({ name: plans[i]?.name ?? '', values: r.middle.map((v, k) => Math.round(v - result!.baseline.middle[k])) }))],
    },
  )
  // One scale for the ranges, from the lowest bad case to the highest good case.
  const lo = $derived(result ? Math.min(result.baseline.bad[last], ...result.options.map((r) => r.bad[last])) : 0)
  const hi = $derived(result ? Math.max(result.baseline.good[last], ...result.options.map((r) => r.good[last])) : 1)
  const at = (v: number) => `${((v - lo) / (hi - lo || 1)) * 100}%`

  // Simulated figures in whole units; a trade's own amount to the cent.
  const money = (v: number, currency: string) => new Intl.NumberFormat(i18n.lang, { style: 'currency', currency, maximumFractionDigits: 0 }).format(v)
  const total = (p: PlanOption) => p.steps.filter((st) => st.side === 'buy').reduce((sum, st) => sum + (toBase(s, Number(st.amount), st.currency || base) ?? 0), 0)
  const signed = (v: number) => `${v >= 0 ? '+' : '−'}${money(Math.abs(v), base)}`

  function change(i: number, f: (p: PlanOption) => void): void {
    f(plans[i])
    edited[i] = true
  }

  function addStep(i: number): void {
    change(i, (p) => {
      const from = p.steps.at(-1)
      p.steps.push({ side: 'buy', broker: from?.broker ?? '', symbol: from?.symbol ?? '', amount: '', currency: from?.currency ?? base, when: today })
    })
  }

  async function choose(i: number): Promise<void> {
    error = ''
    const p = plans[i]
    try {
      await savePlan({
        name: block.title ? `${block.title}: ${p.name}` : p.name,
        note: p.summary,
        done: null,
        steps: p.steps.map((st: OptionStep) => ({ id: '', side: st.side, broker: st.broker, symbol: st.symbol, name: st.name, amount: st.amount, currency: st.currency || undefined, when: st.when, note: st.note ?? '' })),
      })
      chosen = i
      onchosen(t(edited[i] ? 'options.chosenEdited' : 'options.chosenText', { name: p.name }))
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    }
  }

  function open(): void {
    app.view = 'trade'
    window.scrollTo(0, 0)
  }
</script>

<section class="options" aria-label={block.title || t('options.title')}>
  <div class="head">
    {#if block.title}<h3>{block.title}</h3>{/if}
    <label class="years">{t('options.years')} <input type="number" min="1" max="40" bind:value={years} /></label>
  </div>

  {#if chart}<Figure figure={chart} />{/if}

  {#if result}
    <div class="md-table">
      <table class="compare">
        <thead>
          <tr><td></td><th scope="col">{t('options.none')}</th>{#each plans as p, i (i)}<th scope="col" class:chosen={chosen === i}><span class="swatch" style:background="var(--series-{i + 2})"></span>{p.name}</th>{/each}</tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">{t('options.middle', { year: result.baseline.years[last] })}</th>
            <td class="n">{money(result.baseline.middle[last], base)}</td>
            {#each result.options as r, i (i)}<td class="n"><strong>{money(r.middle[last], base)}</strong><span class="delta">{signed(r.middle[last] - result.baseline.middle[last])}</span></td>{/each}
          </tr>
          <tr>
            <th scope="row">{t('options.range')}</th>
            {#each [result.baseline, ...result.options] as r, i (i)}
              <td>
                <span class="range" role="img" aria-label={t('options.rangeLabel', { bad: money(r.bad[last], base), good: money(r.good[last], base) })}>
                  <span class="band" style:left={at(r.bad[last])} style:right="calc(100% - {at(r.good[last])})" style:background="var(--series-{i + 1})"></span>
                  <span class="mid" style:left={at(r.middle[last])}></span>
                </span>
                <span class="small muted num">{money(r.bad[last], base)} – {money(r.good[last], base)}</span>
              </td>
            {/each}
          </tr>
          <tr>
            <th scope="row">{t('options.firstYear')}</th>
            <td class="n">—</td>
            {#each result.options as r, i (i)}<td class="n" class:loss={r.firstYearBad - result.baseline.firstYearBad < 0}>{signed(r.firstYearBad - result.baseline.firstYearBad)}</td>{/each}
          </tr>
          <tr>
            <th scope="row">{t('options.invested')}</th>
            <td class="n">—</td>
            {#each plans as p, i (i)}<td class="n">{money(total(p), base)}{#if result.options[i]?.short > 0}<span class="warn">{t('options.short', { amount: money(result.options[i].short, base) })}</span>{/if}</td>{/each}
          </tr>
        </tbody>
      </table>
    </div>
    <p class="small muted">{busy ? t('options.computing') : t('options.note')}</p>
  {:else if busy}
    <p class="small muted">{t('options.computing')}</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="cards">
    {#each plans as p, i (i)}
      <article class="card plan" class:chosen={chosen === i} class:faded={chosen !== null && chosen !== i} aria-label={p.name}>
        <header>
          <span class="swatch" style:background="var(--series-{i + 2})"></span>
          <h4>{p.name}</h4>
          {#if edited[i]}<span class="pill">{t('options.edited')}</span>{/if}
        </header>
        {#if p.summary}<p>{p.summary}</p>{/if}
        {#if p.pros.length || p.cons.length}
          <ul class="points">
            {#each p.pros as x, k (k)}<li class="pro"><span aria-label={t('options.pro')}>+</span> {x}</li>{/each}
            {#each p.cons as x, k (k)}<li class="con"><span aria-label={t('options.con')}>−</span> {x}</li>{/each}
          </ul>
        {/if}

        {#if adjusting === i}
          <div class="steps editing">
            {#each p.steps as st, k (k)}
              <fieldset>
                <legend>{t('invest.tradeN', { n: k + 1 })}</legend>
                <label>{t('invest.col.symbol')}<input bind:value={() => st.symbol, (v) => change(i, () => (st.symbol = v.toUpperCase()))} /></label>
                <label>{t('invest.col.broker')}<input bind:value={() => st.broker, (v) => change(i, () => (st.broker = v))} /></label>
                <label>{t('invest.amountLabel')}<input inputmode="decimal" bind:value={() => st.amount, (v) => change(i, () => (st.amount = v.replace(',', '.')))} /></label>
                <label>{t('invest.currencyLabel')}<input bind:value={() => st.currency, (v) => change(i, () => (st.currency = v.toUpperCase()))} maxlength="3" /></label>
                <label>{t('invest.col.when')}<input type="date" bind:value={() => st.when ?? '', (v) => change(i, () => (st.when = v || undefined))} /></label>
                <button type="button" class="btn ghost small-btn" onclick={() => change(i, (x) => x.steps.splice(k, 1))}>{t('invest.removeTrade')}</button>
              </fieldset>
            {/each}
            <div class="row wrap">
              <button type="button" class="btn ghost small-btn" onclick={() => addStep(i)}>{t('invest.addTrade')}</button>
              <span class="split">
                <button type="button" class="btn ghost small-btn" onclick={() => change(i, (x) => (x.steps = split(x, parts)))}>{t('options.split')}</button>
                <input type="number" min="1" max="36" bind:value={parts} aria-label={t('options.parts')} />
                <span class="small muted">{t('options.parts')}</span>
              </span>
              <button type="button" class="btn small-btn" onclick={() => (adjusting = null)}>{t('options.doneAdjusting')}</button>
            </div>
          </div>
        {:else}
          <ul class="steps">
            {#each p.steps as st, k (k)}
              <li>
                <span class="side {st.side}">{t(`trade.${st.side}`)}</span>
                <Ticker symbol={st.symbol} />
                <span class="num">{exact(Number(st.amount), st.currency || base)}</span>
                <span class="muted small">{st.broker}{st.when ? ` · ${st.when}` : ''}</span>
              </li>
            {:else}
              <li class="muted small">{t('options.noTrades')}</li>
            {/each}
            {#if p.monthly}<li class="muted small">{t('options.monthly', { amount: money(Number(p.monthly), base) })}</li>{/if}
          </ul>
        {/if}

        <div class="row wrap actions">
          {#if chosen === i}
            <span class="pill ok">{t('options.chosen')}</span>
            <button class="btn ghost small-btn" onclick={open}>{t('options.open')}</button>
          {:else}
            <button class="btn" disabled={chosen !== null || !p.steps.length} onclick={() => choose(i)}>{t('options.choose')}</button>
            {#if adjusting !== i && chosen === null}<button class="btn ghost" onclick={() => (adjusting = i)}>{t('options.adjust')}</button>{/if}
          {/if}
        </div>
      </article>
    {/each}
  </div>
</section>

<style>
  .options {
    display: grid;
    gap: 14px;
    margin: 6px 0;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font-size: 16px;
  }
  .years {
    font-size: 13px;
    color: var(--ink-2);
  }
  .years input {
    width: 4.5em;
    margin-left: 6px;
  }
  .compare tbody th {
    text-align: left;
    font-weight: 500;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .compare thead th.chosen {
    color: var(--accent-strong);
  }
  .compare td strong {
    display: block;
  }
  .delta {
    display: block;
    font-size: 12px;
    color: var(--ink-2);
  }
  .warn {
    display: block;
    font-size: 12px;
    color: var(--warn-ink);
  }
  .loss {
    color: var(--warn-ink);
  }
  .range {
    position: relative;
    display: block;
    min-width: 90px;
    height: 10px;
    margin: 4px 0 2px;
    border-radius: 5px;
    background: var(--line-soft);
  }
  .band {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: 5px;
    opacity: 0.55;
  }
  .mid {
    position: absolute;
    top: -3px;
    width: 2px;
    height: 16px;
    margin-left: -1px;
    background: var(--ink);
  }
  .swatch {
    display: inline-block;
    width: 10px;
    height: 10px;
    margin-right: 6px;
    border-radius: 2px;
    vertical-align: baseline;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 12px;
  }
  .plan {
    display: grid;
    align-content: start;
    gap: 8px;
    margin: 0;
    white-space: normal;
  }
  .plan.chosen {
    outline: 2px solid var(--accent);
  }
  .plan.faded {
    opacity: 0.6;
  }
  .plan header {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .plan h4 {
    margin: 0;
    font-size: 15px;
    flex: 1;
  }
  .plan p {
    margin: 0;
  }
  .points,
  .steps {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 14px;
  }
  .pro span {
    color: var(--ok-ink, #1b7a4e);
    font-weight: 700;
  }
  .con span {
    color: var(--warn-ink);
    font-weight: 700;
  }
  .steps li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
  }
  .side {
    font-size: 12px;
    color: var(--ink-2);
  }
  .editing fieldset {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(90px, 1fr));
    gap: 6px;
    margin: 0;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .editing label {
    display: grid;
    gap: 2px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .editing input {
    min-width: 0;
  }
  .split {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .split input {
    width: 3.5em;
  }
  .actions {
    margin-top: 4px;
  }
  .pill.ok {
    background: var(--accent-tint);
    color: var(--accent-strong);
  }
</style>
