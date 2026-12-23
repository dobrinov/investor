<script lang="ts">
  // How the money could grow over the next 12 months or the whole period,
  // with what could change it numbered on the chart and explained below.
  import { date, whole } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { effect, inMonths, nameOf, pct, period, read, type Outcome, type Outlook, type OutlookState, type Result } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import ExternalLink from '../ExternalLink.svelte'
  import Ask from './Ask.svelte'

  let { state: s, outlook: o, long = $bindable(false) }: { state: OutlookState; outlook: Outlook; long?: boolean } = $props()
  const base = $derived(app.snapshot?.settings.base_currency ?? 'EUR')
  const months = $derived(long ? o.horizon_years * 12 : 12)
  const look = $derived(long ? o.ahead_long : o.ahead_short)

  let counting = $state(true)
  const adding = $derived(counting && s.monthly > 0)
  const r = $derived.by((): Result | null => {
    const plain = long ? o.long : o.year
    if (!adding || !plain) return plain
    try {
      return read<Result>('ahead', { months })
    } catch {
      return null
    }
  })
  // Nothing is changed when the changes are not worth their costs.
  const bands = $derived(r ? (o.hold_everything ? r.unchanged : r.bands) : [])
  const end = $derived(bands.at(-1))

  // --- The chart, in pixels, so text and marks keep their size ---
  let width = $state(0)
  const H = 300
  const small = $derived(width < 560)
  const left = $derived(small ? 0 : 84)
  const right = $derived(small ? 92 : 116)
  const inner = $derived(Math.max(60, width - left - right))
  const paid = (month: number) => (r?.start ?? 0) + (adding ? month * s.monthly : 0)
  const scale = $derived.by(() => {
    if (!r || !end) return null
    const top = Math.max(...bands.map((b) => b.p90), paid(months))
    const low = long ? 0 : Math.min(...bands.map((b) => b.p10), r.start)
    const power = 10 ** Math.floor(Math.log10((top - low) / 4 || 1))
    const step = [1, 2, 5, 10].map((x) => x * power).find((x) => (top - low) / x <= 4.5) ?? power * 10
    const from = Math.floor(low / step) * step
    const to = Math.ceil(top / step) * step
    return { from, to, lines: Array.from({ length: Math.round((to - from) / step) + 1 }, (_, i) => from + i * step) }
  })
  const X = (month: number) => left + (month / months) * inner
  const Y = (v: number) => (scale ? 10 + (1 - (v - scale.from) / (scale.to - scale.from || 1)) * (H - 20) : 0)
  const line = (key: 'p10' | 'p50' | 'p90') => bands.map((b) => `${X(b.month).toFixed(1)},${Y(b[key]).toFixed(1)}`)
  const area = $derived([...line('p90'), ...line('p10').reverse()].join(' '))
  const middleAt = (month: number) => {
    const i = Math.max(1, bands.findIndex((b) => b.month >= month))
    const [a, b] = [bands[i - 1], bands[i]]
    return a && b ? a.p50 + ((b.p50 - a.p50) * (month - a.month)) / (b.month - a.month || 1) : (r?.start ?? 0)
  }
  const ends = $derived.by(() => {
    if (!end) return []
    const [good, middle, poor] = [Y(end.p90), Y(end.p50), Y(end.p10)]
    return [
      { name: t('ol.good'), value: end.p90, y: Math.min(good, middle - 40) },
      { name: t('ol.middle'), value: end.p50, y: middle },
      { name: t('ol.poorShort'), value: end.p10, y: Math.max(poor, middle + 40) },
    ]
  })
  const ticks = $derived((small ? [0, 1] : [0, 1, 2, 3, 4]).map((i) => (months * i) / (small ? 1 : 4)).map((m) => ({ m, label: m === 0 ? t('ol.now') : tick(m) })))
  function tick(m: number): string {
    const d = new Date()
    d.setDate(1)
    d.setMonth(d.getMonth() + Math.round(m))
    return new Intl.DateTimeFormat(app.snapshot?.settings.language ?? 'en', long ? { year: 'numeric' } : { month: 'short', year: 'numeric' }).format(d)
  }

  // --- What could change it ---
  interface Point {
    n: number
    /** Months from now; none for a day that has passed. */
    at: number | null
    when: string
    title: string
    why: string
    act: string
    about: string
    pages: string[]
    outcomes: Outcome[]
  }
  const today = new Date().toISOString().slice(0, 10)
  const points = $derived.by((): Point[] =>
    long
      ? (o.drivers ?? []).map((d, i) => ({
          n: i + 1,
          at: ((d.from_year + d.to_year) / 2) * 12,
          when: d.from_year <= 1 && d.to_year >= o.horizon_years ? t('ol.anyTime') : t('ol.years', { from: Math.max(1, d.from_year), to: d.to_year }),
          title: d.title,
          why: d.why,
          act: d.act,
          about: `driver:${d.id}`,
          pages: d.findings,
          outcomes: d.outcomes,
        }))
      : o.dates.map((d, i) => ({
          n: i + 1,
          at: d.date < today ? null : ((Date.parse(d.date) - Date.parse(today)) / 864e5 / 365.25) * 12,
          when: d.date < today ? `${date(d.date)}, ${t('ol.passed')}` : date(d.date),
          title: d.what,
          why: d.why,
          act: d.act ?? '',
          about: `date:${d.finding}`,
          pages: [d.finding],
          outcomes: d.outcomes,
        })),
  )
  /** Marks on the middle line, lifted where they would cover each other. */
  const marks = $derived.by(() => {
    const placed: { n: number; title: string; x: number; y: number; line: number }[] = []
    if (!bands.length) return placed
    for (const p of points) {
      if (p.at === null) continue
      const x = Math.min(left + inner - 14, Math.max(left + 14, X(p.at)))
      const on = Y(middleAt(Math.min(months, p.at)))
      let y = on
      while (placed.some((m) => Math.abs(m.x - x) < 32 && Math.abs(m.y - y) < 32)) y -= 32
      if (y < 14) {
        y = on
        while (placed.some((m) => Math.abs(m.x - x) < 32 && Math.abs(m.y - y) < 32)) y += 32
      }
      placed.push({ n: p.n, title: p.title, x, y, line: on })
    }
    return placed
  })
  let picked = $state(0)
  function pick(n: number): void {
    picked = picked === n ? 0 : n
    if (picked) document.getElementById(`point-${n}`)?.scrollIntoView({ block: 'nearest' })
  }
  // Around a date it moves today's money; over the years, the result at the end.
  const of = $derived(long ? (end?.p50 ?? s.total) : s.total)
  const touched = (p: Point) => [...new Set(p.outcomes.flatMap((x) => x.effects.map((e) => e.symbol)))]
</script>

<section class="card" aria-labelledby="ahead-title">
  <div class="top">
    <h2 id="ahead-title">{t('ol.ahead')}</h2>
    <div class="switch" role="group" aria-label={t('ol.sim.period')}>
      <button type="button" aria-pressed={!long} onclick={() => ((long = false), (picked = 0))}>{inMonths(12)}</button>
      <button type="button" aria-pressed={long} onclick={() => ((long = true), (picked = 0))}>{period(o.horizon_years * 12)}</button>
    </div>
  </div>
  {#if look}<p class="look"><strong>{look.title}</strong> {look.text}</p>{/if}

  {#if r && scale}
    <div class="legend">
      {#if s.monthly > 0}<label><input type="checkbox" bind:checked={counting} />{t('ol.countMonthly', { amount: whole(s.monthly, base) })}</label>{/if}
      <span><i class="band"></i>{t('ol.range')}</span>
      <span><i class="mid"></i>{t('ol.middle')}</span>
      <span><i class="paid"></i>{t('ol.paidIn')}</span>
    </div>
    <div class="plot" bind:clientWidth={width} style="height: {H + 26}px">
      <svg {width} height={H + 26} role="img" aria-label={t('ol.chartLabel')}>
        {#each scale.lines as v (v)}
          <line x1={left} x2={left + inner} y1={Y(v)} y2={Y(v)} class="grid" />
          {#if !small}<text x={left - 10} y={Y(v) + 4} text-anchor="end">{whole(v, base)}</text>{/if}
        {/each}
        <polygon points={area} class="area" />
        <line x1={X(0)} y1={Y(paid(0))} x2={X(months)} y2={Y(paid(months))} class="put" />
        <polyline points={line('p50').join(' ')} class="line" />
        {#each marks as m (m.n)}{#if m.y !== m.line}<line x1={m.x} x2={m.x} y1={m.y} y2={m.line} class="stem" />{/if}{/each}
        {#each ticks as k (k.m)}<text x={X(k.m)} y={H + 20} text-anchor={k.m === 0 ? 'start' : k.m === months ? 'end' : 'middle'}>{k.label}</text>{/each}
      </svg>
      {#each marks as m (m.n)}
        <button type="button" class="mark" class:on={picked === m.n} aria-pressed={picked === m.n} aria-label="{m.n}. {m.title}" style="left: {m.x}px; top: {m.y}px" onclick={() => pick(m.n)}><span>{m.n}</span></button>
      {/each}
      {#each ends as e (e.name)}<div class="end" style="left: {left + inner + 10}px; top: {e.y}px"><strong class="num">{whole(Math.round(e.value / 100) * 100, base)}</strong>{e.name}</div>{/each}
    </div>
    <p class="muted small">{t('ol.prices')}</p>
    <details>
      <summary>{t('ol.asTable')}</summary>
      <div class="table-wrap">
        <table>
          <thead><tr><th scope="col">{t('ol.after')}</th><th scope="col" class="right">{t('ol.poorShort')}</th><th scope="col" class="right">{t('ol.middle')}</th><th scope="col" class="right">{t('ol.good')}</th><th scope="col" class="right">{t('ol.paidIn')}</th></tr></thead>
          <tbody>{#each bands as b (b.month)}<tr><td>{b.month === 0 ? t('ol.now') : period(b.month)}</td><td class="right num">{whole(b.p10, base)}</td><td class="right num">{whole(b.p50, base)}</td><td class="right num">{whole(b.p90, base)}</td><td class="right num">{whole(paid(b.month), base)}</td></tr>{/each}</tbody>
        </table>
      </div>
    </details>
  {/if}

  <div>
    <h3>{long ? t('ol.pointsLong', { years: o.horizon_years }) : t('ol.pointsYear')}</h3>
    {#if points.length}<p class="muted">{t(long ? 'ol.pointsLongHint' : 'ol.pointsYearHint')}</p>
    {:else}<p>{t(long ? 'ol.pointsOld' : 'ol.noDates')}</p>{/if}
  </div>
  {#if points.length}
    <ol>
      {#each points as p (p.n)}
        <li id="point-{p.n}" class:on={picked === p.n}>
          <div class="what">
            <span class="n" aria-hidden="true">{p.n}</span>
            <div>
              <span class="muted small">{p.when}</span>
              <h4>{p.title}</h4>
              <p>{p.why} {#each o.findings.filter((f) => p.pages.includes(f.id)) as f (f.id)}<ExternalLink href={f.url} />{' '}{/each}</p>
            </div>
          </div>
          <div class="then">
            {#each p.outcomes as x, i (i)}
              <div class="outcome"><span><strong class="num">{pct(x.chance)}</strong> {x.text}</span><strong class="num" class:helps={x.on_mix > 0} class:hurts={x.on_mix < 0}>{effect(x.on_mix, of, base)}</strong></div>
            {/each}
            {#if p.act}<p><strong>{t('ol.whatToDo')}</strong> {p.act}</p>{/if}
            <div class="more">
              {#if touched(p).length}
                <details>
                  <summary>{t('ol.perHolding')}</summary>
                  {#each p.outcomes.filter((x) => x.effects.length) as x, i (i)}
                    <p class="small"><strong>{x.text}:</strong> {#each x.effects as e, k (e.symbol)}{k ? '; ' : ''}{nameOf(e.symbol)} <span class={e.direction}>{t(`ol.${e.direction}`).toLowerCase()}, {t(`ol.size.${e.size}`).toLowerCase()}</span>{/each}</p>
                  {/each}
                </details>
              {/if}
              <Ask about={p.about} label={p.title} outlook={o} />
            </div>
          </div>
        </li>
      {/each}
    </ol>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px 24px;
  }
  h2 {
    font-size: 20px;
  }
  h3 {
    font-size: 18px;
    margin-bottom: 4px;
  }
  h4 {
    margin: 0;
    font-size: 16px;
    line-height: 1.35;
  }
  p {
    margin: 0;
    max-width: 70ch;
  }
  .look {
    font-size: 18px;
    line-height: 1.5;
  }
  .switch {
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 10px;
    background: var(--ground);
  }
  .switch button {
    min-height: 44px;
    padding: 0 18px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--ink-2);
    font: 600 15px var(--sans);
    cursor: pointer;
  }
  .switch button[aria-pressed='true'] {
    background: var(--ink);
    color: var(--surface);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 24px;
    font-size: 14px;
    color: var(--ink-2);
  }
  .legend label {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    color: var(--ink);
    cursor: pointer;
  }
  .legend input {
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--accent);
  }
  .legend i {
    display: inline-block;
    width: 24px;
    margin-right: 8px;
    vertical-align: middle;
    border-top: 3px solid var(--accent);
  }
  .legend .band {
    height: 12px;
    border: 0;
    border-radius: 3px;
    background: var(--accent);
    opacity: 0.25;
  }
  .legend .paid {
    border-top: 2px dashed var(--muted);
  }
  .plot {
    position: relative;
  }
  svg {
    position: absolute;
    left: 0;
    top: 0;
  }
  text {
    font: 12px var(--sans);
    fill: var(--muted);
  }
  .grid {
    stroke: var(--line-soft);
  }
  .area {
    fill: var(--accent);
    opacity: 0.18;
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 3;
    stroke-linejoin: round;
  }
  .put {
    stroke: var(--muted);
    stroke-width: 2;
    stroke-dasharray: 6 5;
  }
  .stem {
    stroke: var(--accent);
  }
  .mark {
    position: absolute;
    width: 32px;
    height: 32px;
    margin: -16px 0 0 -16px;
    padding: 0;
    border: 0;
    background: none;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .mark span,
  .n {
    width: 28px;
    height: 28px;
    flex: none;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font: 600 14px var(--sans);
    box-sizing: border-box;
  }
  .mark span {
    border: 2px solid var(--accent);
    background: var(--surface);
    color: var(--accent);
  }
  .mark.on span,
  .n {
    background: var(--accent);
    color: var(--on-accent);
  }
  .end {
    position: absolute;
    margin-top: -18px;
    font-size: 13px;
    line-height: 18px;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .end strong {
    display: block;
    font-size: 14px;
    color: var(--ink);
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    gap: 12px 28px;
    padding: 18px 12px;
    border-top: 1px solid var(--line);
    scroll-margin: 80px;
  }
  li.on {
    background: var(--accent-soft);
  }
  .what {
    flex: 1 1 300px;
    min-width: 0;
    display: flex;
    gap: 14px;
  }
  .what p {
    margin-top: 4px;
    color: var(--ink-2);
  }
  .then {
    flex: 1 1 340px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .outcome {
    display: flex;
    justify-content: space-between;
    gap: 16px;
  }
  .outcome > strong {
    flex: none;
  }
  .helps {
    color: var(--gain);
  }
  .hurts {
    color: var(--warn);
  }
  .more {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .more :global(.ask:has(.panel)) {
    width: 100%;
  }
  .small {
    font-size: 13px;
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
