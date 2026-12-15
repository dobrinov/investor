<script lang="ts">
  // Investment plans: what you mean to buy or sell, as a series of trades.
  // Tick each trade off once placed (recording it ticks it off by itself),
  // mark the plan done when you finish, and change anything at any time.
  import type { Investment, PlannedTrade } from '../lib/core'
  import { available } from '../lib/assistant.svelte'
  import { cfo } from '../lib/cfo.svelte'
  import { date as formatDate, money, units as formatUnits } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { checkStep, removePlan, savePlan } from '../lib/investments'
  import { app } from '../lib/state.svelte'
  import Ticker from './Ticker.svelte'

  let { brokers, onrecord }: { brokers: string[]; onrecord: (plan: Investment, step: PlannedTrade) => void } = $props()

  const s = $derived(app.snapshot!)
  const base = $derived(s.settings.base_currency)
  const plans = $derived(s.plan.investments ?? [])
  const current = $derived(plans.filter((p) => !p.done))
  const finished = $derived(plans.filter((p) => p.done))
  const cfoReady = available && !!cfo.settings

  let editing = $state<string | null>(null)
  let draft = $state<Investment | null>(null)
  let error = $state('')
  let busy = $state(false)

  function blankStep(): PlannedTrade {
    return { id: '', side: 'buy', broker: brokers[0] ?? '', symbol: '', units: '', amount: '', currency: '', price: '', when: '', note: '', checked: false }
  }

  export function startNew(): void {
    draft = { id: '', name: t('invest.defaultName'), note: '', created: '', steps: [blankStep()] }
    editing = 'new'
    error = ''
  }

  function edit(p: Investment): void {
    draft = JSON.parse(JSON.stringify(p)) as Investment
    editing = p.id
    error = ''
  }

  async function run(work: () => Promise<unknown>): Promise<boolean> {
    busy = true
    error = ''
    try {
      await work()
      return true
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
      return false
    } finally {
      busy = false
    }
  }

  async function save(): Promise<void> {
    if (!draft) return
    const d = draft
    if (await run(() => savePlan({ ...d, steps: d.steps.filter((x) => x.symbol.trim()) }))) {
      editing = null
      draft = null
    }
  }

  function remove(p: Investment): void {
    if (confirm(t('invest.deleteConfirm'))) void run(() => removePlan(p.id))
  }

  function ask(text: string): void {
    app.view = 'cfo'
    window.scrollTo(0, 0)
    void cfo.ask(text)
  }

  function size(x: PlannedTrade): string {
    const parts = []
    if (x.units) parts.push(t('invest.units', { units: formatUnits(x.units) }))
    if (x.amount) parts.push(money(x.amount, x.currency || base))
    return parts.join(' · ')
  }

  const placed = (p: Investment) => p.steps.filter((x) => x.checked).length
  // A trade's size in money, when it can be told: the amount, else units at
  // the planned price. Plans in one currency add up; mixed ones do not.
  const worth = (x: PlannedTrade) => (x.amount ? Number(x.amount) : x.units && x.price ? Number(x.units) * Number(x.price) : NaN)
  function money_of(p: Investment): { done: number; total: number; currency: string } | null {
    const currencies = new Set(p.steps.map((x) => x.currency || base))
    if (currencies.size !== 1 || p.steps.some((x) => Number.isNaN(worth(x)))) return null
    return { currency: [...currencies][0], total: p.steps.reduce((sum, x) => sum + worth(x), 0), done: p.steps.filter((x) => x.checked).reduce((sum, x) => sum + worth(x), 0) }
  }
</script>

<div class="plans">
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if editing === 'new' && draft}
    <div class="card">{@render editor(draft)}</div>
  {/if}

  {#if !current.length && editing !== 'new'}
    <section class="card empty">
      <h2>{t('invest.title')}</h2>
      <p class="muted">{plans.length ? t('invest.allDone') : t('invest.empty')}</p>
    </section>
  {/if}

  {#each current as p (p.id)}
    <div class="card">
      {#if editing === p.id && draft}{@render editor(draft)}{:else}{@render plan(p)}{/if}
    </div>
  {/each}

  {#if finished.length}
    <details class="card finished">
      <summary>{t('invest.doneTitle', { count: finished.length })}</summary>
      {#each finished as p (p.id)}
        {#if editing === p.id && draft}{@render editor(draft)}{:else}{@render plan(p)}{/if}
      {/each}
    </details>
  {/if}
</div>

{#snippet plan(p: Investment)}
  {@const m = money_of(p)}
  {@const prices = p.steps.some((x) => x.price)}
  {@const notes = p.steps.some((x) => x.note)}
  <article class="plan" class:done={!!p.done} aria-label={p.name}>
    <div class="plan-head">
      <div class="plan-title">
        <h2>{p.name}</h2>
        <span class="muted small">
          {t('invest.created', { date: formatDate(p.created) })}
          {#if p.done} · <span class="pill">{t('invest.doneOn', { date: formatDate(p.done) })}</span>{/if}
        </span>
      </div>
      <button class="btn ghost tight" onclick={() => edit(p)} disabled={editing !== null}>{t('invest.edit')}</button>
      {#if cfoReady}<button class="btn ghost tight" onclick={() => ask(t('invest.askPlanText', { name: p.name }))}>{t('invest.askPlan')}</button>{/if}
    </div>
    {#if p.note}<p class="note">{p.note}</p>{/if}
    <div class="progress">
      <div class="progress-line">
        <strong>{t('invest.progress', { done: placed(p), total: p.steps.length })}</strong>
        {#if m}<span class="num muted">{t('invest.moneyOf', { done: money(m.done, m.currency), total: money(m.total, m.currency) })}</span>{/if}
      </div>
      <div class="track" role="progressbar" aria-valuemin="0" aria-valuemax={p.steps.length} aria-valuenow={placed(p)} aria-label={t('invest.progressLabel')}>
        <span style:width="{p.steps.length ? (placed(p) / p.steps.length) * 100 : 0}%"></span>
      </div>
    </div>
    <div class="table-wrap">
      <table>
        <thead>
          <tr>
            <th scope="col">{t('invest.placed')}</th>
            <th>{t('invest.col.side')}</th><th>{t('invest.col.symbol')}</th><th>{t('invest.col.broker')}</th><th class="right">{t('invest.col.size')}</th>{#if prices}<th class="right">{t('invest.col.price')}</th>{/if}<th>{t('invest.col.when')}</th>{#if notes}<th>{t('invest.col.note')}</th>{/if}<th></th>
          </tr>
        </thead>
        <tbody>
          {#each p.steps as x (x.id)}
            <tr class:checked={x.checked}>
              <td>
                <input type="checkbox" aria-label={t('invest.placedFor', { symbol: x.symbol })} checked={!!x.checked} disabled={busy || !!x.entry} onchange={(e) => run(() => checkStep(p, x.id, e.currentTarget.checked))} />
              </td>
              <td>{t(`trade.${x.side}`)}</td>
              <td class="num"><Ticker symbol={x.symbol} name={x.name} isin={x.isin} /></td>
              <td>{x.broker}</td>
              <td class="right num">{size(x)}</td>
              {#if prices}<td class="right num">{x.price ? money(x.price, x.currency || base) : ''}</td>{/if}
              <td class="num">{x.when ? formatDate(x.when) : ''}</td>
              {#if notes}<td class="muted small">{x.note ?? ''}</td>{/if}
              <td class="right">
                {#if x.entry}
                  <button class="link small" onclick={() => (app.view = 'ledger')}>{t('invest.recordedAs', { id: x.entry })}</button>
                {:else if !p.done}
                  <button class="btn ghost tight" onclick={() => onrecord(p, x)}>{t('invest.record')}</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="row actions">
      {#if p.done}
        <button class="btn ghost tight" onclick={() => run(() => savePlan(p, false))} disabled={busy}>{t('invest.reopen')}</button>
      {:else}
        <button class="btn ghost tight" onclick={() => run(() => savePlan(p, true))} disabled={busy}>{t('invest.markDone')}</button>
      {/if}
      <button class="btn ghost tight danger" onclick={() => remove(p)} disabled={busy}>{t('invest.delete')}</button>
    </div>
  </article>
{/snippet}

{#snippet editor(d: Investment)}
  <form class="plan editing" onsubmit={(e) => (e.preventDefault(), save())}>
    <label class="field">{t('invest.name')}<input bind:value={d.name} required /></label>
    <label class="field">{t('invest.note')}<textarea rows="2" bind:value={d.note}></textarea></label>
    <datalist id="plan-brokers">{#each brokers as b (b)}<option value={b}></option>{/each}</datalist>
    <datalist id="plan-symbols">{#each s.instruments as i (i.symbol)}<option value={i.symbol}>{i.name ?? ''}</option>{/each}</datalist>
    {#each d.steps as x, i (i)}
      <fieldset class="step">
        <legend>{t('invest.tradeN', { n: i + 1 })}</legend>
        <div class="grid">
          <label class="field">{t('invest.col.side')}
            <select bind:value={x.side}><option value="buy">{t('trade.buy')}</option><option value="sell">{t('trade.sell')}</option></select>
          </label>
          <label class="field">{t('invest.col.symbol')}<input list="plan-symbols" bind:value={x.symbol} autocapitalize="characters" /></label>
          <label class="field">{t('invest.col.broker')}<input list="plan-brokers" bind:value={x.broker} /></label>
          <label class="field">{t('invest.unitsLabel')}<input inputmode="decimal" bind:value={x.units} /></label>
          <label class="field">{t('invest.amountLabel')}<input inputmode="decimal" bind:value={x.amount} /></label>
          <label class="field">{t('invest.currencyLabel')}<input bind:value={x.currency} maxlength="3" placeholder={base} /></label>
          <label class="field">{t('invest.col.price')}<input inputmode="decimal" bind:value={x.price} /></label>
          <label class="field">{t('invest.col.when')}<input type="date" bind:value={x.when} /></label>
          <label class="field wide">{t('invest.col.note')}<input bind:value={x.note} /></label>
        </div>
        <div class="row">
          <label class="choice"><input type="checkbox" bind:checked={x.checked} disabled={!!x.entry} />{x.entry ? t('invest.recordedAs', { id: x.entry }) : t('invest.placed')}</label>
          <button type="button" class="btn ghost tight" onclick={() => d.steps.splice(i, 1)}>{t('invest.removeTrade')}</button>
        </div>
      </fieldset>
    {/each}
    <div class="row actions">
      <button type="button" class="btn ghost" onclick={() => d.steps.push(blankStep())}>{t('invest.addTrade')}</button>
      <span class="spacer"></span>
      <button type="button" class="btn ghost" onclick={() => ((editing = null), (draft = null))}>{t('invest.cancel')}</button>
      <button class="btn" disabled={busy}>{t('invest.save')}</button>
    </div>
  </form>
{/snippet}

<style>
  .plans {
    display: flex;
    flex-direction: column;
    gap: 20px;
    min-width: 0;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }
  .empty h2 {
    font-size: 18px;
  }
  .empty p {
    margin: 0;
  }
  .plan-title {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-right: auto;
  }
  .plan-title h2 {
    font-size: 18px;
  }
  .progress {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 14px 0 6px;
  }
  .progress-line {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 4px 12px;
    font-size: 14px;
  }
  .track {
    height: 8px;
    border-radius: 4px;
    background: var(--line-soft);
    overflow: hidden;
  }
  .track span {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 4px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .finished .plan {
    border-top: 1px solid var(--line);
    margin-top: 14px;
    padding-top: 14px;
  }
  .plan.done {
    opacity: 0.85;
  }
  .plan-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }
  .note {
    margin: 6px 0 0;
    white-space: pre-wrap;
  }
  tr.checked td:not(:first-child):not(:last-child) {
    color: var(--muted);
    text-decoration: line-through;
  }
  .actions {
    margin-top: 10px;
  }
  .tight {
    min-height: 32px;
    padding: 0 10px;
  }
  .danger {
    color: var(--bad, #b42318);
  }
  .link {
    border: 0;
    padding: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
  }
  .editing .field {
    display: grid;
    gap: 4px;
  }
  .editing textarea {
    font: inherit;
  }
  .step {
    margin: 12px 0 0;
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 10px 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 8px 10px;
    margin-bottom: 8px;
  }
  .grid .wide {
    grid-column: 1 / -1;
  }
  .spacer {
    flex: 1;
  }
  .finished {
    padding: 16px 20px;
  }
  .finished summary {
    cursor: pointer;
    font-weight: 600;
  }
</style>
