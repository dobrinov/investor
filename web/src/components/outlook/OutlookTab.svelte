<script lang="ts">
  // Asking for an outlook and showing the latest one.
  import { tick } from 'svelte'
  import { available, modelSetup } from '../../lib/assistant.svelte'
  import { canRead } from '../../lib/claude'
  import { date } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { askForOutlook, stepName, outlookAsking as asking, period, type OutlookState, type Simulation } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import Balance from './Balance.svelte'
  import Consent from './Consent.svelte'

  let { state: s, onsimulate, onopen, again = $bindable(false) }: { state: OutlookState; onsimulate: () => void; onopen: (x: Simulation) => void; again?: boolean } = $props()
  const o = $derived(s.outlook)
  let picked = $state<number | null>(null)
  const years = $derived(picked ?? o?.horizon_years ?? 10)
  let list = $state(false)
  const securities = $derived(s.holdings.some((h) => h.symbol))

  async function ask(): Promise<void> {
    if (!s.consent) await app.outlookWrite('agree', {})
    list = false
    await askForOutlook(years, async () => {
      again = false
      await tick()
      document.getElementById('verdict')?.scrollIntoView({ block: 'center' })
    })
  }
</script>

{#if asking.busy}
  <section class="hero" aria-live="polite">
    <h2>{t(stepName(asking.step))}</h2>
    <ol>
      <li class:now={asking.step === 'read'}><span>{t('ol.doing.read')}</span><span>{asking.step === 'read' ? t('ol.working') : t('ol.done')}</span></li>
      <li class:now={asking.step === 'advise'}><span>{t('ol.doing.advise')}</span><span>{t(asking.step === 'read' ? 'ol.next' : asking.step === 'advise' ? 'ol.working' : 'ol.done')}</span></li>
      <li class:now={asking.step === 'scenarios'}><span>{t('ol.doing.scenarios')}</span><span>{t(asking.step === 'scenarios' ? 'ol.working' : 'ol.next')}</span></li>
    </ol>
    <p>{t('ol.stopKeeps')}</p>
    <div><button class="btn ghost" onclick={() => asking.stop()}>{t('ol.stop')}</button></div>
  </section>
{:else if !canRead()}
  <section class="card">
    <h2>{t('ol.needTitle')}</h2>
    <p>{t('ol.needsClaude')} {t('ol.simulateWithout')}</p>
    {#if available}<div><button class="btn" onclick={() => modelSetup.wanted++}>{t('ol.setUp')}</button></div>{/if}
  </section>
{:else if !securities}
  <section class="card"><h2>{t('ol.emptyTitle')}</h2><p>{t('ol.empty')}</p></section>
{:else if !o || again}
  <section class="hero">
    <h2>{t('ol.askTitle')}</h2>
    <p>{t('ol.askWhy')}</p>
    <fieldset>
      <legend>{t('ol.when')}</legend>
      {#each s.horizons as y (y)}<label class:on={years === y}><input type="radio" name="horizon" checked={years === y} onchange={() => (picked = y)} />{period(y * 12)}</label>{/each}
    </fieldset>
    <div class="row">
      {#if s.consent}<button class="btn white" onclick={ask}>{t('ol.askNow')}</button>{/if}
      {#if o}<button class="btn clear" onclick={() => (again = false)}>{t('common.cancel')}</button>{/if}
      {#if s.consent}<button class="btn clear" aria-expanded={list} onclick={() => (list = !list)}>{t('ol.sent.show')}</button>{/if}
    </div>
  </section>
  {#if !s.consent || list}
    <Consent state={s} {years}>
      {#if !s.consent}<div class="row"><button class="btn" onclick={ask}>{t('ol.agree')}</button><span class="muted small">{t('ol.agreeOnce')}</span></div>{/if}
    </Consent>
  {/if}
{/if}

{#if asking.error}
  <div class="notice" role="alert">
    <strong>{t('ol.failed')}</strong> {asking.error} {#if o}{t('ol.keptFrom', { date: date(o.made) })}{/if}
    {#if asking.refused}<details><summary>{t('ol.showAnswer')}</summary><pre>{asking.refused}</pre></details>{/if}
  </div>
{/if}

{#if o && !again}
  {#if o.stale}<div class="notice"><strong>{t('ol.staleTitle')}</strong> {t('ol.stale', { date: date(o.made) })}</div>{/if}
  {#if canRead() && !asking.busy}
    <div class="row">
      <button class="btn ghost" aria-expanded={list} onclick={() => (list = !list)}>{t('ol.sent.show')}</button>
    </div>
  {/if}
  {#if list}<Consent state={s} {years} />{/if}
  <Balance state={s} outlook={o} {onsimulate} {onopen} />
{/if}

<style>
  .hero {
    background: var(--side);
    color: #fff;
    border-radius: 12px;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .hero h2 {
    font-size: 24px;
    line-height: 1.3;
    max-width: 30ch;
    text-wrap: balance;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .card h2 {
    font-size: 18px;
  }
  p {
    margin: 0;
    max-width: 68ch;
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  legend {
    font-weight: 600;
    margin-bottom: 8px;
  }
  fieldset label {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    padding: 0 16px;
    border: 1px solid var(--side-text);
    border-radius: 8px;
    font-weight: 600;
    cursor: pointer;
  }
  fieldset label.on {
    background: #fff;
    border-color: #fff;
    color: #111821;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .btn.white {
    background: #fff;
    border-color: #fff;
    color: #174a94;
  }
  .btn.clear {
    background: none;
    border-color: var(--side-text);
    color: #fff;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    max-width: 640px;
    color: var(--side-text);
  }
  ol li {
    display: flex;
    justify-content: space-between;
    gap: 20px;
    padding: 10px 0;
    border-bottom: 1px solid #2a3542;
  }
  ol li.now {
    color: #fff;
  }
  .small {
    font-size: 13px;
  }
  pre {
    max-height: 260px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 12px;
  }
  summary {
    cursor: pointer;
    min-height: 36px;
    display: flex;
    align-items: center;
  }
</style>
