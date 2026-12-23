<script lang="ts">
  // Dates to watch with what each outcome could do to each holding, and
  // Claude's predictions for the next 12 months with how each was reached.
  import { date, whole } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { nameOf, pct, type OutlookState, type WatchDate } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import ExternalLink from '../ExternalLink.svelte'
  import Ask from './Ask.svelte'
  import Steps from './Steps.svelte'

  let { state: s }: { state: OutlookState } = $props()
  const o = $derived(s.outlook)
  const base = $derived(app.snapshot?.settings.base_currency ?? 'EUR')
  let open = $state(0)
  const p = $derived(o?.predictions[open] ?? o?.predictions[0])
  const page = (id: string) => o?.findings.find((f) => f.id === id)
  const touched = (d: WatchDate) => [...new Set(d.outcomes.flatMap((x) => x.effects.map((e) => e.symbol)))]
</script>

{#if !o}
  <section class="card"><p>{t('ol.noneYet')}</p></section>
{:else}
  <section class="card" aria-labelledby="dates-title">
    <h2 id="dates-title">{t('ol.dates')}</h2>
    <p class="muted">{t('ol.datesHint')}</p>
    {#each o.dates as d (d.finding)}
      {@const f = page(d.finding)}
      <article>
        <h3><span class="num">{date(d.date)}</span> {d.what}</h3>
        <p>{d.why} {#if f}<ExternalLink href={f.url} /> <span class="muted small">{t('ol.readOn', { date: date(f.read_on) })}</span>{/if}</p>
        <div class="table-wrap">
          <table>
            <thead><tr><th scope="col">{t('ol.outcome')}</th><th scope="col">{t('ol.chance')}</th>{#each touched(d) as x (x)}<th scope="col">{x}</th>{/each}<th scope="col" class="right">{t('ol.allMoney')}</th></tr></thead>
            <tbody>
              {#each d.outcomes as x, i (i)}
                <tr>
                  <th scope="row">{x.text}</th>
                  <td class="num">{pct(x.chance)}</td>
                  {#each touched(d) as symbol (symbol)}
                    {@const e = x.effects.find((y) => y.symbol === symbol)}
                    <td>{#if e}<strong class={e.direction}>{t(`ol.${e.direction}`)}</strong><br /><span class="muted small">{t(`ol.size.${e.size}`)}</span>{:else}<span class="muted">—</span>{/if}</td>
                  {/each}
                  <td class="right"><strong class="num">{x.on_mix > 0 ? '+' : x.on_mix < 0 ? '−' : ''}{pct(Math.abs(x.on_mix), 2)}</strong><br /><span class="muted small num">{whole((x.on_mix / 10000) * s.total, base)}</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <Ask about="date:{d.finding}" label={d.what} outlook={o} />
      </article>
    {:else}<p>{t('ol.noDates')}</p>{/each}
  </section>

  <section class="card" aria-labelledby="pred-title">
    <h2 id="pred-title">{t('ol.predictions')}</h2>
    <p class="muted">{t('ol.predictionsHint')}</p>
    <div class="split">
      <div class="list">
        {#each o.predictions as x, i (x.id)}
          <button type="button" aria-pressed={p?.id === x.id} onclick={() => (open = i)}><strong class="num">{pct(x.chance)}</strong><span>{x.question}<br /><span class="muted small">{t('ol.settles', { date: date(x.settles) })}</span></span></button>
        {/each}
      </div>
      {#if p}
        <div class="detail" aria-live="polite">
          <h3>{p.question}</h3>
          <Steps view={p} findings={o.findings} />
          <h4>{t('ol.rule')}</h4><p>{p.rule}</p>
          {#if p.against.length}<h4>{t('ol.against')}</h4>{#each p.against as a, i (i)}<p>{a}</p>{/each}{/if}
          <h4>{t('ol.changeMind')}</h4><p>{p.change_mind}</p>
          {#key p.id}<Ask about="prediction:{p.id}" label={p.question} outlook={o} />{/key}
        </div>
      {/if}
    </div>
  </section>
{/if}

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 {
    font-size: 18px;
  }
  h3 {
    font-size: 16px;
    line-height: 1.4;
  }
  h4 {
    margin: 12px 0 2px;
    font-size: 14px;
  }
  p {
    margin: 0;
    max-width: 78ch;
  }
  article {
    border-top: 1px solid var(--line);
    padding: 16px 0 8px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  th[scope='row'] {
    text-transform: none;
    letter-spacing: 0;
    font-size: 14px;
    color: var(--ink);
  }
  td {
    vertical-align: top;
  }
  .helps {
    color: var(--gain);
  }
  .hurts {
    color: var(--warn);
  }
  .split {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 20px;
    align-items: start;
  }
  .list button {
    display: flex;
    gap: 14px;
    width: 100%;
    padding: 12px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink);
    font: inherit;
    font-size: 15px;
    line-height: 1.4;
    text-align: left;
    cursor: pointer;
  }
  .list button[aria-pressed='true'] {
    background: var(--accent-tint);
  }
  .list button strong {
    flex: 0 0 44px;
  }
  .detail {
    padding: 18px;
    border-radius: 10px;
    background: var(--surface-2);
  }
  .detail h3 {
    margin-bottom: 10px;
  }
  .small {
    font-size: 13px;
  }
</style>
