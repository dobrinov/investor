<script lang="ts">
  // The range 8 in 10 results fall in, its middle, and the middle of leaving
  // the portfolio unchanged. Hover or use the table for the figures.
  import { whole } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { period, type Result } from '../../lib/outlook.svelte'

  let { result: r, base }: { result: Result; base: string } = $props()
  const W = 640
  const H = 220
  const L = 8
  const all = $derived([...r.bands, ...r.unchanged].flatMap((b) => [b.p10, b.p90, b.p50]))
  const low = $derived(Math.min(...all))
  const high = $derived(Math.max(...all))
  const X = (month: number) => L + (month / r.months) * (W - 2 * L)
  const Y = (v: number) => 12 + (1 - (v - low) / (high - low || 1)) * (H - 24)
  const line = (list: Result['bands'], key: 'p10' | 'p50' | 'p90') => list.map((b) => `${X(b.month).toFixed(1)},${Y(b[key]).toFixed(1)}`)
  const area = $derived([...line(r.bands, 'p90'), ...line(r.bands, 'p10').reverse()].join(' '))
  let at = $state<number | null>(null)
  function move(e: PointerEvent): void {
    const box = (e.currentTarget as SVGElement).getBoundingClientRect()
    const month = ((e.clientX - box.left) / box.width) * r.months
    at = r.bands.reduce((best, b, i) => (Math.abs(b.month - month) < Math.abs(r.bands[best].month - month) ? i : best), 0)
  }
  const when = (month: number) => (month === 0 ? t('ol.now') : period(month))
</script>

<figure>
  <div class="legend muted"><span><i class="band"></i>{t('ol.range')}</span><span><i class="mid"></i>{t('ol.middle')}</span>{#if !r.same}<span><i class="same"></i>{t('ol.middleSame')}</span>{/if}</div>
  <div class="plot">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <svg viewBox="0 0 {W} {H}" role="img" aria-label={t('ol.chartLabel')} onpointermove={move} onpointerleave={() => (at = null)}>
      <line x1={L} x2={W - L} y1={Y(r.start)} y2={Y(r.start)} class="start" />
      <polygon points={area} class="area" />
      {#if !r.same}<polyline points={line(r.unchanged, 'p50').join(' ')} class="unchanged" />{/if}
      <polyline points={line(r.bands, 'p50').join(' ')} class="line" />
      {#if at !== null}<line x1={X(r.bands[at].month)} x2={X(r.bands[at].month)} y1="0" y2={H} class="cross" /><circle cx={X(r.bands[at].month)} cy={Y(r.bands[at].p50)} r="5" class="dot" />{/if}
    </svg>
    {#if at !== null}
      {@const b = r.bands[at]}
      <div class="tip" style="left: {Math.min(72, (b.month / r.months) * 100)}%"><strong>{when(b.month)}</strong><br />{t('ol.good')}: <span class="num">{whole(b.p90, base)}</span><br />{t('ol.middle')}: <span class="num">{whole(b.p50, base)}</span><br />{t('ol.poorShort')}: <span class="num">{whole(b.p10, base)}</span></div>
    {/if}
  </div>
  <details>
    <summary>{t('ol.asTable')}</summary>
    <div class="table-wrap">
      <table>
        <thead><tr><th scope="col">{t('ol.after')}</th><th scope="col" class="right">{t('ol.poorShort')}</th><th scope="col" class="right">{t('ol.middle')}</th><th scope="col" class="right">{t('ol.good')}</th><th scope="col" class="right">{t('ol.middleSame')}</th></tr></thead>
        <tbody>{#each r.bands as b, i (b.month)}<tr><td>{when(b.month)}</td><td class="right num">{whole(b.p10, base)}</td><td class="right num">{whole(b.p50, base)}</td><td class="right num">{whole(b.p90, base)}</td><td class="right num">{whole(r.unchanged[i].p50, base)}</td></tr>{/each}</tbody>
      </table>
    </div>
  </details>
</figure>

<style>
  figure {
    margin: 0;
  }
  .plot {
    position: relative;
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
    touch-action: pan-y;
  }
  .area {
    fill: var(--accent);
    opacity: 0.16;
  }
  .line,
  .unchanged {
    fill: none;
    stroke-width: 2;
    stroke: var(--accent);
    stroke-linejoin: round;
  }
  .unchanged {
    stroke: var(--muted);
    stroke-dasharray: 5 4;
  }
  .start {
    stroke: var(--line);
  }
  .cross {
    stroke: var(--field);
  }
  .dot {
    fill: var(--accent);
    stroke: var(--surface);
    stroke-width: 2;
  }
  .tip {
    position: absolute;
    top: 4px;
    margin-left: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface);
    font-size: 13px;
    line-height: 1.5;
    pointer-events: none;
    white-space: nowrap;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 18px;
    font-size: 13px;
    margin-bottom: 6px;
  }
  .legend i {
    display: inline-block;
    width: 18px;
    height: 0;
    margin-right: 6px;
    vertical-align: middle;
    border-top: 2px solid var(--accent);
  }
  .legend .band {
    height: 10px;
    border: 0;
    background: var(--accent);
    opacity: 0.25;
  }
  .legend .same {
    border-top: 2px dashed var(--muted);
  }
  summary {
    cursor: pointer;
    min-height: 40px;
    display: flex;
    align-items: center;
    font-size: 14px;
    color: var(--accent);
  }
</style>
