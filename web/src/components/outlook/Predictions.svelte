<script lang="ts">
  // Claude's predictions for the next 12 months, with how each was reached.
  import { date } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { pct, type Outlook } from '../../lib/outlook.svelte'
  import Ask from './Ask.svelte'
  import Steps from './Steps.svelte'

  let { outlook: o }: { outlook: Outlook } = $props()
  let open = $state(0)
  const p = $derived(o.predictions[open] ?? o.predictions[0])
</script>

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
