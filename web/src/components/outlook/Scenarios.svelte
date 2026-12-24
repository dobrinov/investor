<script lang="ts">
  // How the period could go: scenarios that rule each other out, the most
  // likely first, with what each does to the mix. Claude says what happens
  // and how likely it is; the app works out every result.
  import { canRead } from '../../lib/claude'
  import { whole } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { askForScenarios, inMonths, outlookAsking as asking, pct, period, scenarioState, simulate, type Outlook, type Simulation } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'

  let { outlook: o, long, onopen }: { outlook: Outlook; long: boolean; onopen: (x: Simulation) => void } = $props()
  const base = $derived(app.snapshot?.settings.base_currency ?? 'EUR')
  const months = $derived(long ? o.horizon_years * 12 : 12)
  const rows = $derived.by(() => {
    void app.snapshot
    return (o.scenarios ?? [])
      .filter((x) => x.months === months)
      .flatMap((x) => {
        try {
          const r = simulate(x)
          return [{ x, start: r.start, same: r.same, chance: r.likelihood ?? 0, asIs: r.unchanged[r.unchanged.length - 1], then: r.bands[r.bands.length - 1] }]
        } catch {
          return []
        }
      })
  })
  const other = $derived(10000 - rows.reduce((sum, r) => sum + r.chance, 0))
  const same = $derived(rows.every((r) => r.same))
  const rate = (chance: number) => t(chance >= 5000 ? 'ol.scen.likely' : chance >= 2000 ? 'ol.scen.possible' : 'ol.scen.unlikely')
  const signed = (n: number) => `${n < 0 ? '−' : '+'}${whole(Math.abs(n), base)}`
</script>

<section class="card" aria-labelledby="scen-title">
  <div>
    <h2 id="scen-title">{t('ol.scen.title', { period: long ? period(months) : inMonths(12) })}</h2>
    {#if rows.length}<p class="muted">{t('ol.scen.hint', { amount: whole(rows[0].start, base) })}</p>{/if}
  </div>
  {#if rows.length}
    <div class="table-wrap">
      <table>
        <thead><tr><th scope="col">{t('ol.scen.one')}</th><th scope="col">{t('ol.scen.likelihood')}</th><th scope="col" class="right">{t('ol.asIs')}</th>{#if !same}<th scope="col" class="right">{t('ol.suggested')}</th>{/if}<th scope="col" class="right">{t('ol.scen.range')}</th><th scope="col"><span class="sr-only">{t('ol.scen.open')}</span></th></tr></thead>
        <tbody>
          {#each rows as { x, start, chance, asIs, then } (x.id)}
            <tr>
              <th scope="row">
                <strong>{x.name}</strong>
                {#if x.summary}<p>{x.summary.text}</p>{/if}
                <ul class="muted">{#each (x.conditions ?? []).filter((c) => c.set !== 'either') as c, i (i)}<li>{t(`ol.set.${c.set}`)}: {c.text}</li>{/each}</ul>
              </th>
              <td data-label={t('ol.scen.likelihood')}><strong class="num big">{pct(chance)}</strong> <span class="muted">{rate(chance)}</span><span class="bar" aria-hidden="true"><i style="width: {chance / 100}%"></i></span></td>
              <td class="right num" data-label={t('ol.asIs')}><strong class:loss={asIs.p50 < start}>{signed(asIs.p50 - start)}</strong></td>
              {#if !same}<td class="right num" data-label={t('ol.suggested')}><strong class:loss={then.p50 < start}>{signed(then.p50 - start)}</strong></td>{/if}
              <td class="right num" data-label={t('ol.scen.range')}>{whole(then.p10, base)} – {whole(then.p90, base)}</td>
              <td class="right"><button class="btn ghost" aria-label={t('ol.scen.openOne', { name: x.name })} onclick={() => onopen(x)}>{t('ol.scen.open')}</button></td>
            </tr>
          {/each}
          {#if other >= 100}<tr class="other"><th scope="row">{t('ol.scen.other')}</th><td data-label={t('ol.scen.likelihood')}><strong class="num big">{pct(other)}</strong></td><td colspan={same ? 3 : 4}></td></tr>{/if}
        </tbody>
      </table>
    </div>
  {:else if !asking.busy}
    <p>{t('ol.scen.none')}</p>
  {/if}
  {#if asking.step === 'scenarios'}<p class="muted" role="status">{t('ol.step3')}</p>
  {:else if canRead() && !asking.busy}<div><button class="btn ghost" onclick={() => askForScenarios()}>{t(rows.length ? 'ol.scen.again' : 'ol.scen.build')}</button></div>{/if}
  {#if scenarioState.error}<p class="error" role="alert">{t('ol.scen.failed')} {scenarioState.error}</p>{/if}
</section>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    font-size: 20px;
  }
  p {
    margin: 0;
    max-width: 78ch;
  }
  th,
  td {
    vertical-align: top;
  }
  thead th {
    position: relative;
  }
  th[scope='row'] {
    text-transform: none;
    letter-spacing: 0;
    font-size: 14px;
    font-weight: 400;
    line-height: 1.45;
    color: var(--ink);
    border-bottom-color: var(--line-soft);
    min-width: 260px;
  }
  th[scope='row'] strong {
    font-size: 15px;
  }
  ul {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    font-size: 13px;
  }
  td.num {
    white-space: nowrap;
  }
  .big {
    font-size: 18px;
  }
  .bar {
    display: block;
    width: 130px;
    max-width: 100%;
    height: 6px;
    margin-top: 6px;
    border-radius: 3px;
    background: var(--line);
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--accent);
  }
  .loss {
    color: var(--warn);
  }
  /* On a phone each scenario is a card, as the holdings are. */
  @media (max-width: 640px) {
    table,
    tbody {
      display: block;
    }
    thead {
      display: none;
    }
    tr {
      display: grid;
      grid-template-columns: 1fr 1fr;
      padding: 10px 0;
      border-bottom: 1px solid var(--line);
    }
    td,
    th[scope='row'] {
      border: 0;
      padding: 6px 8px;
      text-align: left;
      min-width: 0;
    }
    td:empty {
      display: none;
    }
    td[data-label]::before {
      content: attr(data-label);
      display: block;
      font: 13px var(--sans);
      color: var(--muted);
    }
    th[scope='row'],
    td:last-child {
      grid-column: 1 / -1;
    }
  }
</style>
