<script lang="ts">
  // Choices side by side, each in its own tab with the same controls for the
  // person and for Claude. The core works out every result.
  import { untrack } from 'svelte'
  import { canRead, FORCES } from '../../lib/claude'
  import { date, money, whole } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { Asking, clean, kindName, nameOf, pct, period, record, simulate, type OutlookState, type Result, type Simulation } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import RangeChart from './RangeChart.svelte'

  let { state: s, kinds, start = null, first = '' }: { state: OutlookState; kinds: string[]; start?: Partial<Simulation> | null; first?: string } = $props()
  const base = $derived(app.snapshot?.settings.base_currency ?? 'EUR')
  const held = $derived(s.holdings.filter((h) => h.symbol))
  const asking = new Asking()
  let text = $state('')
  let error = $state('')

  const fresh = (more: Partial<Simulation> = {}): Simulation => ({
    id: '',
    name: t('ol.sim.numbered', { n: s.simulations.length + 1 }),
    shares: Object.fromEntries(s.holdings.map((h) => [h.symbol, h.share])),
    months: 12,
    parts: 1,
    commission: '2',
    gap: 10,
    by: 'hand',
    ...more,
  })

  // The simulation being changed; saved shortly after the last change.
  const opening = untrack(() => s.simulations.find((x) => x.id === first) ?? s.simulations[0])
  let selected = $state(opening?.id ?? 'new')
  let edit = $state<Simulation | null>(opening ? structuredClone(opening) : null)
  function open(id: string): void {
    flush()
    selected = id
    const found = s.simulations.find((x) => x.id === id)
    edit = found ? structuredClone(found) : null
    result = null
    error = ''
  }

  let result = $state.raw<Result | null>(null)
  let saving: ReturnType<typeof setTimeout> | undefined
  let running: ReturnType<typeof setTimeout> | undefined
  const over = $derived(edit ? Object.entries(edit.shares).reduce((sum, [k, x]) => sum + (k ? x : 0), 0) - 10000 : 0)
  $effect(() => {
    void app.snapshot
    if (!edit) return
    const now = $state.snapshot(edit) as Simulation
    clearTimeout(running)
    if (over > 0) return
    running = setTimeout(() => {
      try {
        result = simulate(now)
        error = ''
      } catch (e) {
        error = e instanceof Error ? e.message : String(e)
      }
    }, 60)
    return () => clearTimeout(running)
  })
  $effect(() => () => flush())

  /** Something was changed by hand: save it soon. */
  function touched(): void {
    if (!edit) return
    const cash = 10000 - Object.entries(edit.shares).reduce((sum, [k, x]) => sum + (k ? x : 0), 0)
    if (cash >= 0) edit.shares[''] = cash
    clearTimeout(saving)
    saving = setTimeout(flush, 700)
  }
  function flush(): void {
    if (saving === undefined) return
    clearTimeout(saving)
    saving = undefined
    if (edit?.id && over <= 0) void keep($state.snapshot(edit) as Simulation)
  }
  async function keep(x: Simulation): Promise<Simulation | null> {
    try {
      return (await app.outlookWrite('save_simulation', { simulation: clean(x) })) as Simulation
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
      return null
    }
  }
  async function add(x: Simulation): Promise<void> {
    flush()
    const saved = await keep(x)
    if (saved) open(saved.id)
  }
  // Opened from the outlook or from Try changes.
  untrack(() => {
    if (start) void add(fresh(start))
  })
  async function remove(): Promise<void> {
    if (!edit) return
    clearTimeout(saving)
    saving = undefined
    await app.outlookWrite('remove_simulation', { id: edit.id })
    open(s.simulations[0]?.id ?? 'new')
  }

  async function ask(words: string): Promise<void> {
    const got = words.trim()
    if (!got) return
    await asking.run(async (one) => {
      const list = await one<Simulation[]>('simulate', { text: got })
      let first = ''
      for (const x of list) {
        const saved = await keep(x)
        if (!saved) break
        first ||= saved.id
        await record('simulation', { id: saved.id })
      }
      text = ''
      if (first) open(first)
    })
  }
  async function summarise(): Promise<void> {
    flush()
    await asking.run(async (one) => {
      const out = await one<{ summaries: unknown; pick: { id: string } }>('summarise', {})
      await app.outlookWrite('summaries', out)
      for (const x of s.simulations) await record('simulation', { id: x.id })
      const id = selected
      const found = s.simulations.find((x) => x.id === id)
      if (found) edit = structuredClone(found)
    })
  }

  // --- Conditions and new holdings ---
  const soon = () => new Date(Date.now() + 90 * 864e5).toISOString().slice(0, 10)
  let force = $state(2)
  let way = $state(1)
  function addCondition(): void {
    if (!edit) return
    const f = FORCES[force]
    const shift = (n: number) => FORCES.map((_, i) => (i === force ? n * way * 100 : 0))
    const words = `${t(`pos.force.${f}` as 'pos.force.growth')}: ${t(`pos.force.${f}.${way > 0 ? 'high' : 'low'}` as 'pos.force.growth.high')}`
    edit.conditions = [...(edit.conditions ?? []), { text: words, date: soon(), chance: 5000, set: 'yes', shift_yes: shift(1), shift_no: shift(-0.4) }]
    loosen()
  }
  /** Claude's chance for all together holds only for its own conditions. */
  function loosen(): void {
    if (edit) delete edit.joint
    touched()
  }
  let ticker = $state('')
  let kind = $state('short_bonds')
  function addHolding(): void {
    const symbol = ticker.trim().toUpperCase()
    if (!edit || !symbol || symbol in edit.shares) return
    edit.kinds = { ...edit.kinds, [symbol]: kind }
    edit.shares[symbol] = 0
    ticker = ''
    touched()
  }
  async function setCost(symbol: string, value: string): Promise<void> {
    try {
      await app.outlookWrite('set_cost', { symbol, percent: value.trim() === '' ? null : Number(value) })
      error = ''
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    }
  }

  // --- Comparing ---
  const end = (r: Result) => r.bands[r.bands.length - 1]
  const rows = $derived.by(() => {
    void app.snapshot
    return s.simulations.flatMap((x) => {
      try {
        return [{ x, r: simulate(x) }]
      } catch {
        return []
      }
    })
  })
  const picked = $derived(rows.find((r) => r.x.id === s.pick?.simulation))
  const better = $derived(picked && rows.filter((r) => r !== picked && r.x.months === picked.x.months && end(r.r).p50 > end(picked.r).p50).sort((a, b) => end(b.r).p50 - end(a.r).p50)[0])
  const signed = (n: number) => `${n < 0 ? '−' : n > 0 ? '+' : ''}${whole(Math.abs(n), base)}`
  const saved = $derived(s.simulations.find((x) => x.id === edit?.id))
  const summaryOld = $derived(!!edit?.summary && (saved?.summary_stale || JSON.stringify(clean({ ...edit, name: '' })) !== JSON.stringify(clean({ ...(saved ?? edit), name: '' }))))
</script>

<div class="tabs" role="tablist" aria-label={t('ol.tab.simulations')}>
  {#each s.simulations as x (x.id)}<button role="tab" aria-selected={selected === x.id} onclick={() => open(x.id)}>{x.name}</button>{/each}
  <button role="tab" aria-selected={selected === 'new'} onclick={() => open('new')}>+ {t('ol.sim.new')}</button>
</div>

{#if selected === 'new' || !edit}
  <section class="card two" aria-label={t('ol.sim.new')}>
    <div>
      <h2>{t('ol.sim.hand')}</h2>
      <p class="muted">{t('ol.sim.handWhy')}</p>
      <div><button class="btn" onclick={() => add(fresh())} disabled={s.simulations.length >= s.most_simulations}>{t('ol.sim.start')}</button></div>
      {#if s.simulations.length >= s.most_simulations}<p class="muted small">{t('ol.sim.full', { n: s.most_simulations })}</p>{/if}
    </div>
    <div>
      <h2>{t('ol.sim.ask')}</h2>
      {#if !canRead()}<p class="muted">{t('ol.needsClaude')}</p>
      {:else if !s.consent}<p class="muted">{t('ol.sim.agreeFirst')}</p>
      {:else}
        <form onsubmit={(e) => (e.preventDefault(), ask(text))}>
          <label class="field">{t('ol.sim.describe')}<textarea class="input" rows="3" maxlength="1000" bind:value={text}></textarea></label>
          <div class="row">
            {#if asking.busy}<button type="button" class="btn ghost" onclick={() => asking.stop()}>{t('ol.stop')}</button>
            {:else}<button class="btn">{t('ol.sim.askSend')}</button><button type="button" class="btn ghost" onclick={() => ask(t('ol.sim.scenariosText'))}>{t('ol.sim.scenarios')}</button>{/if}
          </div>
          <p class="muted small">{asking.busy ? t('ol.thinking') : t('ol.ask.typed')}</p>
        </form>
      {/if}
    </div>
  </section>
{:else}
  <section class="card" aria-label={edit.name}>
    <div class="row between">
      <label class="field name">{t('ol.sim.name')}<input class="input" maxlength="60" bind:value={edit.name} oninput={touched} /></label>
      <div class="row">
        <button class="btn ghost" onclick={() => edit && add({ ...($state.snapshot(edit) as Simulation), id: '', name: t('ol.sim.copyOf', { name: edit.name }).slice(0, 60) })}>{t('ol.sim.copy')}</button>
        <button class="btn ghost" onclick={remove}>{t('ol.sim.delete')}</button>
      </div>
    </div>
    {#if edit.summary}<p class="summary">{edit.summary.text} {#if summaryOld}<span class="pill warn">{t('ol.sim.oldSummary')}</span>{/if}</p>{/if}
    <div class="work">
      <div class="controls">
        <h3>{t('ol.sim.mix')}</h3>
        {#each [...held.map((h) => h.symbol), ...Object.keys(edit.kinds ?? {})] as symbol (symbol)}
          <div class="share">
            <span><strong>{symbol}</strong>{#if edit.kinds?.[symbol]} <span class="muted small">{kindName(edit.kinds[symbol])}</span>{/if}</span>
            <input type="range" min="0" max="100" step="1" aria-label={t('ol.sim.shareOf', { name: symbol })} value={(edit.shares[symbol] ?? 0) / 100} oninput={(e) => ((edit!.shares[symbol] = Math.round(e.currentTarget.valueAsNumber * 100)), touched())} />
            <input class="input num" type="number" min="0" max="100" step="0.1" aria-label={t('ol.sim.percentOf', { name: symbol })} value={(edit.shares[symbol] ?? 0) / 100} onchange={(e) => ((edit!.shares[symbol] = Math.round(Math.max(0, Math.min(100, e.currentTarget.valueAsNumber || 0)) * 100)), touched())} />
          </div>
        {/each}
        <div class="share cash"><strong>{t('pos.cash')}</strong><span></span><span class="num">{pct(Math.max(0, -over), 1)}</span></div>
        {#if over > 0}<p class="error" role="alert">{t('ol.sim.over', { n: pct(over, 1) })}</p>{/if}
        <details>
          <summary>{t('ol.sim.addHolding')}</summary>
          <form class="row" onsubmit={(e) => (e.preventDefault(), addHolding())}>
            <label class="field">{t('ol.sim.ticker')}<input class="input" maxlength="12" bind:value={ticker} /></label>
            <label class="field">{t('pos.countsAs')}<select class="input" bind:value={kind}>{#each kinds.filter((k) => k !== 'cash') as k (k)}<option value={k}>{kindName(k)}</option>{/each}</select></label>
            <button class="btn ghost">{t('ol.sim.addIt')}</button>
          </form>
        </details>

        <h3>{t('ol.sim.conditions')}</h3>
        {#each edit.conditions ?? [] as c, i (i)}
          <fieldset>
            <legend class="sr-only">{c.text}</legend>
            <input class="input" aria-label={t('ol.sim.what')} maxlength="300" bind:value={c.text} oninput={touched} />
            <div class="row">
              <label class="field">{t('ol.sim.day')}<input class="input" type="date" bind:value={c.date} onchange={touched} /></label>
              <label class="field">{t('ol.sim.chancePct')}<input class="input num short" type="number" min="0" max="100" value={c.chance / 100} onchange={(e) => ((c.chance = Math.round(Math.max(0, Math.min(100, e.currentTarget.valueAsNumber || 0)) * 100)), loosen())} /></label>
              <button class="btn ghost" aria-label={t('ol.sim.removeOf', { name: c.text })} onclick={() => ((edit!.conditions = edit!.conditions!.filter((_, j) => j !== i)), loosen())}>{t('ol.sim.remove')}</button>
            </div>
            <div class="row" role="radiogroup" aria-label={c.text}>
              {#each ['yes', 'no', 'either'] as const as v (v)}<label class="pick" class:on={c.set === v}><input type="radio" name="c{i}" checked={c.set === v} onchange={() => ((c.set = v), loosen())} />{t(`ol.set.${v}`)}</label>{/each}
            </div>
          </fieldset>
        {/each}
        {#if (edit.conditions?.length ?? 0) < 6}
          <div class="row">
            <label class="field">{t('ol.sim.force')}<select class="input" bind:value={force}>{#each FORCES as f, i (f)}<option value={i}>{t(`pos.force.${f}` as 'pos.force.growth')}</option>{/each}</select></label>
            <label class="field">{t('ol.sim.way')}<select class="input" bind:value={way}><option value={1}>{t(`pos.force.${FORCES[force]}.high` as 'pos.force.growth.high')}</option><option value={-1}>{t(`pos.force.${FORCES[force]}.low` as 'pos.force.growth.low')}</option></select></label>
            <button class="btn ghost" onclick={addCondition}>{t('ol.sim.addCondition')}</button>
          </div>
        {/if}

        <h3>{t('ol.sim.how')}</h3>
        <div class="grid">
          <label class="field">{t('ol.sim.period')}<select class="input" bind:value={edit.months} onchange={() => ((edit!.parts = Math.min(edit!.parts, edit!.months)), touched())}>{#each [6, 12, 36, 120, 240] as m (m)}<option value={m}>{period(m)}</option>{/each}</select></label>
          <label class="field">{t('ol.sim.parts')}<input class="input num" type="number" min="1" max={Math.min(24, edit.months)} value={edit.parts} onchange={(e) => ((edit!.parts = Math.round(Math.max(1, Math.min(24, edit!.months, e.currentTarget.valueAsNumber || 1)))), (e.currentTarget.value = String(edit!.parts)), touched())} /></label>
          <label class="field">{t('ol.sim.commission', { currency: base })}<input class="input num" type="number" min="0" max="1000" step="0.5" value={edit.commission} onchange={(e) => ((edit!.commission = String(Math.max(0, Math.min(1000, e.currentTarget.valueAsNumber || 0)))), touched())} /></label>
          <label class="field">{t('ol.sim.gap')}<input class="input num" type="number" min="0" max="5" step="0.05" value={edit.gap / 100} onchange={(e) => ((edit!.gap = Math.round(Math.max(0, Math.min(5, e.currentTarget.valueAsNumber || 0)) * 100)), touched())} /></label>
        </div>
        <details>
          <summary>{t('ol.sim.fundCosts')}</summary>
          <p class="muted small">{t('ol.sim.fundCostsHint')}</p>
          <div class="grid">
            {#each [...held.map((h) => h.symbol), ...Object.keys(edit.kinds ?? {})] as symbol (symbol)}
              <label class="field">{symbol}, %<input class="input num" type="number" min="0" max="5" step="0.01" value={(() => { const c = s.holdings.find((h) => h.symbol === symbol)?.cost; return c ? c.bp / 100 : '' })()} onchange={(e) => setCost(symbol, e.currentTarget.value)} /></label>
            {/each}
          </div>
        </details>
      </div>

      <div class="result" aria-live="polite">
        {#if result}
          {@const e = end(result)}
          <dl class="ends">
            <div><dt>{t('ol.poor')}</dt><dd class="num">{whole(e.p10, base)}</dd></div>
            <div><dt>{t('ol.middle')}</dt><dd class="num big">{whole(e.p50, base)}</dd></div>
            <div><dt>{t('ol.goodLong')}</dt><dd class="num">{whole(e.p90, base)}</dd></div>
          </dl>
          <RangeChart {result} {base} />
          <p>{#if result.same}{t('ol.sim.same')}{:else}{t('ol.sim.versus', { middle: signed(e.p50 - result.unchanged[result.unchanged.length - 1].p50), beats: result.beats ?? 0 })}{/if}</p>
          <p>{#if result.likelihood !== null}<strong>{t('ol.sim.likelihood', { n: pct(result.likelihood) })}</strong> {result.likelihood_assumed ? t('ol.sim.unrelated') : ''}{:else if edit.conditions?.length}{t('ol.sim.noLikelihood')}{/if}</p>
          <table class="costs">
            <caption>{t('ol.costs', { period: period(result.months) })}</caption>
            <tbody>
              <tr><th scope="row">{t('ol.costs.commission')}</th><td class="right num">{money(result.costs.commission, base)}</td></tr>
              <tr><th scope="row">{t('ol.costs.gap')}</th><td class="right num">{money(result.costs.gap, base)}</td></tr>
              <tr><th scope="row">{t('ol.costs.fund')}{#if result.costs.fund_unknown.length}<br /><span class="warn-text">{t('ol.costs.unknown', { names: result.costs.fund_unknown.join(', ') })}</span>{/if}</th><td class="right num">{money(result.costs.fund, base)}</td></tr>
              <tr><th scope="row">{t('ol.costs.tax')}{#if result.costs.tax_unknown.length}<br /><span class="warn-text">{t('ol.costs.unknown', { names: result.costs.tax_unknown.join(', ') })}</span>{:else if !result.tax_verified}<br /><span class="muted">{t('ol.costs.taxUnverified')}</span>{/if}</th><td class="right num">{money(result.costs.tax, base)}</td></tr>
              <tr class="total"><th scope="row">{t(result.costs.fund_unknown.length || result.costs.tax_unknown.length ? 'ol.costs.atLeast' : 'ol.costs.total')}</th><td class="right num">{money(result.costs.total, base)}</td></tr>
            </tbody>
          </table>
          {#if result.estimated.length}<p class="muted small">{t('ol.sim.estimated', { kinds: result.estimated.map(kindName).join(', ') })}</p>{/if}
        {/if}
      </div>
    </div>
  </section>
{/if}
{#if error || asking.error}<p class="error" role="alert">{error || asking.error}</p>{/if}

{#if rows.length > 1}
  <section class="card" aria-labelledby="cmp-title">
    <div class="row between">
      <h2 id="cmp-title">{t('ol.compare')}</h2>
      {#if canRead() && s.consent}{#if asking.busy}<button class="btn ghost" onclick={() => asking.stop()}>{t('ol.stop')}</button>{:else}<button class="btn" onclick={summarise}>{t('ol.pick.ask')}</button>{/if}{/if}
    </div>
    {#if s.pick}
      <div class="pickbox">
        <p><strong>{picked ? t('ol.pick.would', { name: picked.x.name }) : t('ol.pick.none')}</strong> {#if s.pick.stale}<span class="pill warn">{t('ol.pick.stale')}</span>{/if}</p>
        <p>{s.pick.why}</p>
        {#if picked}<p class="muted small">{t('ol.pick.figures', { middle: whole(end(picked.r).p50, base), poor: whole(end(picked.r).p10, base), average: signed(picked.r.average), period: period(picked.x.months) })} {#if better}{t('ol.pick.better', { name: better.x.name, middle: whole(end(better.r).p50, base) })}{/if}</p>{/if}
      </div>
    {/if}
    <div class="table-wrap">
      <table>
        <thead><tr><th scope="col">{t('ol.sim.one')}</th><th scope="col" class="right">{t('ol.chance')}</th><th scope="col" class="right">{t('ol.poorShort')}</th><th scope="col" class="right">{t('ol.middle')}</th><th scope="col" class="right">{t('ol.good')}</th><th scope="col" class="right">{t('ol.average')}</th><th scope="col" class="right">{t('ol.costsShort')}</th><th scope="col" class="right">{t('ol.after')}</th></tr></thead>
        <tbody>
          {#each rows as { x, r } (x.id)}
            <tr><th scope="row"><strong>{x.name}</strong><br /><span class="muted">{t(x.by === 'claude' ? 'ol.byClaude' : 'ol.byYou')}</span></th><td class="right num">{r.likelihood === null ? '—' : pct(r.likelihood)}</td><td class="right num">{whole(end(r).p10, base)}</td><td class="right num"><strong>{whole(end(r).p50, base)}</strong></td><td class="right num">{whole(end(r).p90, base)}</td><td class="right num">{signed(r.average)}</td><td class="right num">{whole(r.costs.total, base)}{r.costs.fund_unknown.length || r.costs.tax_unknown.length ? '+' : ''}</td><td class="right">{period(r.months)}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="muted small">{t('ol.compareHint')}</p>
  </section>
{/if}
<p class="muted small">{t('ol.sim.note', { date: date('2026-12-23') })} {#each rows[0]?.r.sources ?? result?.sources ?? [] as u, i (u)}<a class="md-link" href={u} target="_blank" rel="noopener noreferrer">{new URL(u).host.replace('www.', '')}</a>{i === 0 ? ', ' : ''}{/each}</p>

<style>
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tabs button {
    min-height: 44px;
    max-width: 260px;
    padding: 0 16px;
    border-radius: 8px;
    border: 1px solid var(--field);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-size: 14px;
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tabs button[aria-selected='true'] {
    background: var(--ink);
    border-color: var(--ink);
    color: var(--surface);
    font-weight: 600;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .two,
  .work {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 24px 36px;
    align-items: start;
  }
  .two > div,
  .controls,
  .result,
  form {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  h2 {
    font-size: 18px;
  }
  h3 {
    font-size: 15px;
    margin-top: 6px;
  }
  p {
    margin: 0;
    max-width: 78ch;
  }
  .row,
  form.row {
    display: flex;
    flex-direction: row;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 10px;
  }
  .between {
    justify-content: space-between;
  }
  .name {
    flex: 1 1 240px;
    max-width: 420px;
  }
  textarea {
    padding: 10px 12px;
    border: 1px solid var(--field);
    border-radius: 8px;
    background: var(--surface);
    color: var(--ink);
    font: 15px var(--sans);
    width: 100%;
  }
  .share {
    display: grid;
    grid-template-columns: minmax(0, 8em) minmax(0, 1fr) 84px;
    gap: 10px;
    align-items: center;
    font-size: 14px;
  }
  .share input[type='range'] {
    width: 100%;
    min-height: 44px;
    accent-color: var(--accent);
  }
  .cash {
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .cash .num {
    text-align: right;
    font-weight: 600;
  }
  fieldset {
    margin: 0;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .small {
    font-size: 13px;
  }
  .short {
    width: 80px !important;
  }
  .pick {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 14px;
    border: 1px solid var(--field);
    border-radius: 8px;
    font-size: 14px;
    cursor: pointer;
  }
  .pick.on {
    border-color: var(--accent);
    background: var(--accent-tint);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
    gap: 10px;
    align-items: end;
  }
  summary {
    cursor: pointer;
    min-height: 44px;
    display: flex;
    align-items: center;
    font-weight: 600;
    font-size: 14px;
    color: var(--accent);
  }
  .ends {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    margin: 0;
    align-items: end;
  }
  dt {
    font-size: 13px;
    color: var(--muted);
  }
  dd {
    margin: 2px 0 0;
    font-weight: 600;
  }
  .big {
    font-size: 22px;
  }
  .costs caption {
    text-align: left;
    font-weight: 600;
    padding: 8px 0;
  }
  th[scope='row'] {
    text-transform: none;
    letter-spacing: 0;
    font-size: 14px;
    font-weight: 400;
    color: var(--ink);
    border-bottom-color: var(--line-soft);
  }
  .costs th,
  .costs td {
    padding: 8px 0;
  }
  .total th,
  .total td {
    font-weight: 600;
    border-bottom: 0;
  }
  .warn-text {
    color: var(--warn);
    font-size: 13px;
  }
  .summary {
    font-size: 15px;
  }
  .pickbox {
    padding: 14px 16px;
    border-radius: 10px;
    background: var(--accent-soft);
    border: 1px solid var(--accent-tint);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
</style>
