<script lang="ts">
  // Positioning: Claude's outlook on the whole portfolio,
  // simulations side by side, how predictions turned out, and the current
  // conditions with how the mix fits them.
  import Conditions from '../components/Conditions.svelte'
  import Predictions from '../components/outlook/Predictions.svelte'
  import OutlookTab from '../components/outlook/OutlookTab.svelte'
  import Simulations from '../components/outlook/Simulations.svelte'
  import TrackRecord from '../components/outlook/TrackRecord.svelte'
  import { available } from '../lib/assistant.svelte'
  import { canRead } from '../lib/claude'
  import { t } from '../lib/i18n.svelte'
  import { loadOutlook, outlookAsking as asking, stepName, type Simulation } from '../lib/outlook.svelte'
  import { analyse } from '../lib/positioning'
  import { app } from '../lib/state.svelte'

  const TABS = ['outlook', 'simulations', 'record', 'conditions'] as const
  let tab = $state<(typeof TABS)[number]>('outlook')
  const s = $derived.by(() => {
    void app.snapshot
    return loadOutlook()
  })
  const kinds = $derived(analyse()?.kinds ?? [])
  let start = $state.raw<Partial<Simulation> | null>(null)
  let first = $state('')
  function go(to: (typeof TABS)[number]): void {
    start = null
    first = ''
    tab = to
  }

  // A new outlook can be asked for from every tab.
  let again = $state(false)
  const form = $derived(tab === 'outlook' && !asking.busy && (!s?.outlook || again || !canRead()))
  const askable = $derived(available && !!s?.holdings.some((h) => h.symbol) && !form && !(tab === 'outlook' && asking.busy))
  function ask(): void {
    again = !asking.busy
    go('outlook')
  }

  /** A scenario in its own tab; added again when it was deleted or changed. */
  function openScenario(x: Simulation): void {
    go('simulations')
    if (s?.simulations.some((y) => y.id === x.id && y.outlook)) first = x.id
    else start = { ...x, id: '' }
  }
  /** The suggested mix, ready to change. */
  function fromOutlook(): void {
    const o = s?.outlook
    if (!o) return
    start = { name: t('ol.sim.fromOutlook'), shares: Object.fromEntries(o.suggestions.map((x) => [x.symbol, x.share_suggested])), kinds: Object.fromEntries(o.suggestions.filter((x) => x.new).map((x) => [x.symbol, x.kind])), parts: o.parts, by: 'claude' }
    tab = 'simulations'
  }
  /** The mix after Try changes; amounts become whole shares of what can be simulated. */
  function fromChanges(values: Record<string, number>): void {
    const names = s?.holdings.map((h) => h.symbol) ?? []
    const total = names.reduce((sum, n) => sum + (values[n] ?? 0), 0)
    const shares = Object.fromEntries(names.filter(Boolean).map((n) => [n, Math.floor(((values[n] ?? 0) / total) * 10000)]))
    shares[''] = 10000 - Object.values(shares).reduce((sum, x) => sum + x, 0)
    start = { name: t('ol.sim.fromChanges'), shares }
    tab = 'simulations'
  }
</script>

<header>
  <div class="top">
    <div>
      <h1>{t('nav.positioning')}</h1>
      <p class="muted">{t('pos.subtitle')}</p>
    </div>
    {#if askable}<button class="btn" onclick={ask}>{asking.busy ? t(stepName(asking.step)) : s?.outlook ? t('ol.new') : t('ol.askNow')}</button>{/if}
  </div>
  <div class="tabs" role="tablist" aria-label={t('nav.positioning')}>
    {#each TABS as id (id)}<button role="tab" id="pos-{id}" aria-selected={tab === id} aria-controls="pos-panel" onclick={() => go(id)}>{t(`ol.tab.${id}`)}</button>{/each}
  </div>
</header>

<div class="panel" role="tabpanel" id="pos-panel" aria-labelledby="pos-{tab}">
  {#if s}
    {#if tab === 'outlook'}<OutlookTab state={s} bind:again onsimulate={fromOutlook} onopen={openScenario} />
    {:else if tab === 'simulations'}<Simulations state={s} {kinds} {start} {first} />
    {:else if tab === 'record'}{#if s.outlook}<Predictions outlook={s.outlook} />{/if}<TrackRecord state={s} />
    {:else}<Conditions onsimulate={fromChanges} />{/if}
    {#if tab !== 'conditions'}<p class="muted note">{t('ol.estimates')}</p>{/if}
  {/if}
</div>

<style>
  h1 {
    font-size: 26px;
    margin: 0 0 4px;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px 24px;
  }
  .top > div {
    flex: 1 1 300px;
  }
  header p {
    margin: 0;
    max-width: 68ch;
  }
  .tabs {
    display: flex;
    gap: 0 22px;
    margin: 10px 0 20px;
    border-bottom: 1px solid var(--field);
    overflow-x: auto;
  }
  .tabs button {
    min-height: 44px;
    padding: 0;
    border: 0;
    border-bottom: 3px solid transparent;
    background: none;
    color: var(--ink-2);
    font: 600 15px var(--sans);
    white-space: nowrap;
    cursor: pointer;
  }
  .tabs button[aria-selected='true'] {
    color: var(--ink);
    border-bottom-color: var(--accent);
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .note {
    margin: 0;
    font-size: 13px;
    max-width: 90ch;
  }
</style>
