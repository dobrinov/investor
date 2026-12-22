<script lang="ts">
  // Portfolio map: every holding as a tile sized by its value, grouped by
  // what it is, coloured by its gain, by how it fits today's conditions or
  // by its kind. Click a tile for its figures; the table below says the same.
  import { money } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { analyse, FAMILIES, fitWord } from '../lib/positioning'
  import { app } from '../lib/state.svelte'
  import { squarify, type Rect } from '../lib/treemap'

  type Mode = 'gain' | 'fit' | 'kind'
  let mode = $state<Mode>('gain')
  let width = $state(0)
  const height = $derived(Math.round(Math.max(360, Math.min(640, width * 0.58))))
  const s = $derived(app.snapshot!)
  const base = $derived(s.settings.base_currency)
  const a = $derived.by(() => {
    void app.snapshot
    return analyse('now', 5)
  })

  interface Tile {
    id: string
    label: string
    name: string
    group: string
    value: number
    gain: number | null
    fit: number | null
  }

  const tiles = $derived.by((): Tile[] => {
    if (!a) return []
    const bySymbol = new Map<string, { gain: number; cost: number }>()
    for (const v of s.valuations) {
      const g = bySymbol.get(v.symbol) ?? { gain: 0, cost: 0 }
      g.gain += Number(v.gain ?? 0)
      g.cost += Number(v.cost)
      bySymbol.set(v.symbol, g)
    }
    const gainOf = (symbol: string) => {
      const g = bySymbol.get(symbol)
      return g && g.cost > 0 ? (g.gain / g.cost) * 100 : null
    }
    return [
      ...a.holdings.map((h) => ({
        id: h.symbol || 'cash',
        label: h.symbol || t('pos.cash'),
        name: h.name,
        group: h.kind,
        value: h.value,
        gain: h.symbol ? gainOf(h.symbol) : null,
        fit: h.fit,
      })),
      ...a.unclassified.map((u) => ({ id: u.symbol, label: u.symbol, name: u.name, group: 'unsorted', value: u.value, gain: gainOf(u.symbol), fit: null })),
    ].filter((x) => x.value > 0 && x.group !== 'cash')
  })
  // Cash and private stakes keep their value whatever the markets do, so
  // they are named below the map instead of filling most of it.
  const steady = $derived.by(() => {
    if (!a) return []
    const cash = a.holdings.filter((h) => h.kind === 'cash').reduce((sum, h) => sum + h.value, 0)
    return [...(cash > 0 ? [{ name: t('pos.cash'), value: cash }] : []), ...a.left_out.filter((p) => p.value > 0)]
  })
  const total = $derived(tiles.reduce((sum, x) => sum + x.value, 0))
  const groupName = (g: string) => (g === 'unsorted' ? t('map.unsorted') : t(`pos.kind.${g}` as 'pos.kind.cash'))

  const GAP = 3
  const HEAD = 22
  const layout = $derived.by(() => {
    const groups = [...new Set(tiles.map((x) => x.group))].map((g) => ({ g, items: tiles.filter((x) => x.group === g) }))
    const rects = squarify(
      groups.map((g) => g.items.reduce((sum, x) => sum + x.value, 0)),
      { x: 0, y: 0, w: width, h: height },
    )
    return groups.map((g, i) => {
      const r = rects[i]
      const head = r.h > 70 && r.w > 90 ? HEAD : 0
      const inner: Rect = { x: r.x + GAP, y: r.y + head + GAP, w: Math.max(0, r.w - 2 * GAP), h: Math.max(0, r.h - head - 2 * GAP) }
      const cells = squarify(
        g.items.map((x) => x.value),
        inner,
      )
      return { ...g, rect: r, head, cells: g.items.map((x, j) => ({ tile: x, r: cells[j] })) }
    })
  })

  // Colours: green for gains and good fit, orange for losses and poor fit.
  function colour(x: Tile): string {
    if (mode === 'kind') {
      const family = FAMILIES[x.group] ?? 'other'
      return `var(--map-${family})`
    }
    const v = mode === 'gain' ? x.gain : x.fit
    if (v === null) return 'var(--surface)'
    const k = Math.min(1, Math.abs(v) / (mode === 'gain' ? 30 : 3))
    const strength = Math.round(12 + k * 48)
    return `color-mix(in srgb, ${v >= 0 ? 'var(--gain)' : 'var(--warn)'} ${strength}%, var(--surface))`
  }
  const pct = (v: number) => `${v >= 0 ? '+' : '−'}${Math.abs(v).toFixed(1)}%`
  const share = (v: number) => (total > 0 ? `${((v / total) * 100).toFixed(1)}%` : '')
  const detail = (x: Tile) => [x.label, x.name, money(x.value, base), share(x.value), x.gain !== null ? t('map.gain', { value: pct(x.gain) }) : '', x.fit !== null ? t('map.fitToday', { word: t(`pos.fit.${fitWord(x.fit)}` as 'pos.fit.good') }) : ''].filter(Boolean).join(' · ')

  let picked = $state<string | null>(null)
  const pickedTile = $derived(tiles.find((x) => x.id === picked) ?? null)
</script>

<header class="page-head">
  <h1>{t('nav.mosaic')}</h1>
  <p class="muted">{t('map.subtitle')}</p>
</header>

{#if !tiles.length}
  <section class="card"><p class="muted">{t('map.empty')}</p></section>
{:else}
  {@const notShown = steady.map((x) => `${x.name} ${money(x.value, base)}`).join(' · ')}
  <section class="card map-card" aria-labelledby="map-title">
    <div class="row-head">
      <h2 id="map-title" class="sr-only">{t('nav.mosaic')}</h2>
      <div class="modes" role="group" aria-label={t('map.colourBy')}>
        <span class="muted small">{t('map.colourBy')}</span>
        {#each ['gain', 'fit', 'kind'] as const as m (m)}
          <button class="chip" aria-pressed={mode === m} onclick={() => (mode = m)}>{t(`map.mode.${m}`)}</button>
        {/each}
      </div>
      <span class="muted small num">{money(total, base)}</span>
    </div>
    {#if mode === 'fit' && !a?.reading}<p class="muted small">{t('map.noReading')}</p>{/if}
    <div class="map" bind:clientWidth={width} style="height: {height}px">
      {#if width > 0}
        {#each layout as g (g.g)}
          {#if g.head}
            <div class="group-head" style="left: {g.rect.x + GAP}px; top: {g.rect.y}px; width: {g.rect.w - 2 * GAP}px; height: {HEAD}px">
              <span>{groupName(g.g)}</span><span class="num">{share(g.items.reduce((sum, x) => sum + x.value, 0))}</span>
            </div>
          {/if}
          {#each g.cells as c (c.tile.id)}
            {@const big = c.r.w > 74 && c.r.h > 44}
            <button
              class="tile"
              class:on={picked === c.tile.id}
              style="left: {c.r.x}px; top: {c.r.y}px; width: {Math.max(0, c.r.w - GAP)}px; height: {Math.max(0, c.r.h - GAP)}px; background: {colour(c.tile)}"
              title={detail(c.tile)}
              aria-label={`${groupName(g.g)}: ${detail(c.tile)}`}
              onclick={() => (picked = picked === c.tile.id ? null : c.tile.id)}
            >
              {#if big}
                <strong>{c.tile.label}</strong>
                <span class="num">{mode === 'gain' && c.tile.gain !== null ? pct(c.tile.gain) : mode === 'fit' && c.tile.fit !== null ? t(`pos.fit.${fitWord(c.tile.fit)}` as 'pos.fit.good') : share(c.tile.value)}</span>
                {#if c.r.h > 80}<span class="num sub">{money(c.tile.value, base)}</span>{/if}
              {:else if c.r.w > 34 && c.r.h > 18}
                <span class="tiny">{c.tile.label}</span>
              {/if}
            </button>
          {/each}
        {/each}
      {/if}
    </div>
    <div class="scale muted small">
      {#if mode === 'kind'}
        {#each ['stocks', 'bonds', 'real', 'cash', 'other'] as f (f)}<span><i style="background: var(--map-{f})"></i>{t(`map.family.${f}` as 'map.family.stocks')}</span>{/each}
      {:else}
        <span><i style="background: color-mix(in srgb, var(--warn) 60%, var(--surface))"></i>{mode === 'gain' ? t('map.loss') : t('map.hurts')}</span>
        <span><i class="blank"></i>{mode === 'gain' ? t('map.noGain') : t('map.neutral')}</span>
        <span><i style="background: color-mix(in srgb, var(--gain) 60%, var(--surface))"></i>{mode === 'gain' ? t('map.profit') : t('map.helps')}</span>
      {/if}
    </div>
    {#if steady.length}<p class="muted small">{t('map.notShown', { list: notShown })}</p>{/if}
    {#if pickedTile}
      <p class="picked" role="status"><strong>{pickedTile.label}</strong> {detail(pickedTile).slice(pickedTile.label.length)}</p>
    {/if}
  </section>

  <details class="card">
    <summary>{t('map.asTable')}</summary>
    <div class="table-wrap">
      <table>
        <thead><tr><th>{t('pos.holding')}</th><th>{t('pos.countsAs')}</th><th class="right">{t('map.value')}</th><th class="right">{t('pos.share')}</th><th class="right">{t('map.gainCol')}</th></tr></thead>
        <tbody>
          {#each [...tiles].sort((p, q) => q.value - p.value) as x (x.id)}
            <tr><td><strong>{x.label}</strong>{#if x.name} <span class="muted small">{x.name}</span>{/if}</td><td>{groupName(x.group)}</td><td class="right num">{money(x.value, base)}</td><td class="right num">{share(x.value)}</td><td class="right num">{x.gain !== null ? pct(x.gain) : '—'}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </details>
{/if}

<style>
  .page-head {
    margin-bottom: 20px;
  }
  h1 {
    font-size: 26px;
    margin: 0 0 4px;
  }
  .page-head p {
    margin: 0;
  }
  .map-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-bottom: 20px;
    --map-stocks: color-mix(in srgb, var(--part-securities) 45%, var(--surface));
    --map-bonds: color-mix(in srgb, var(--part-private) 45%, var(--surface));
    --map-real: color-mix(in srgb, var(--part-metals) 45%, var(--surface));
    --map-cash: color-mix(in srgb, var(--part-cash) 45%, var(--surface));
    --map-other: color-mix(in srgb, var(--part-crypto) 40%, var(--surface));
  }
  .row-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .modes {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .chip {
    min-height: 36px;
    padding: 0 14px;
    border-radius: 18px;
    border: 1px solid var(--field);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-size: 14px;
    cursor: pointer;
  }
  .chip[aria-pressed='true'] {
    background: var(--ink);
    color: var(--surface);
    border-color: var(--ink);
  }
  .small {
    font-size: 13px;
  }
  p {
    margin: 0;
  }
  .map {
    position: relative;
    width: 100%;
    overflow: hidden;
    border-radius: 8px;
    background: var(--ground);
  }
  .group-head {
    position: absolute;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink);
    overflow: hidden;
    white-space: nowrap;
  }
  .group-head span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tile {
    position: absolute;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: flex-start;
    gap: 2px;
    padding: 6px 8px;
    border: none;
    border-radius: 4px;
    color: var(--ink);
    font: inherit;
    font-size: 13px;
    text-align: left;
    overflow: hidden;
    cursor: pointer;
    box-sizing: border-box;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ink) 10%, transparent);
  }
  .tile strong {
    font-size: 14px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tile .sub {
    font-size: 12px;
    opacity: 0.85;
  }
  .tile .tiny {
    font-size: 11px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .tile:hover,
  .tile.on {
    outline: 2px solid var(--ink);
    outline-offset: -2px;
  }
  .tile:focus-visible {
    outline: 3px solid var(--accent);
    outline-offset: -3px;
  }
  .scale {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
  }
  .scale span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .scale i.blank {
    background: var(--surface);
    border: 1px solid var(--line);
    box-sizing: border-box;
  }
  .scale i {
    width: 14px;
    height: 14px;
    border-radius: 3px;
    display: inline-block;
  }
  .picked {
    font-size: 14px;
  }
  details summary {
    cursor: pointer;
    font-weight: 500;
  }
</style>
