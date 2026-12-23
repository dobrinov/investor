<script lang="ts">
  // What came true, from the prediction log, and what Claude can learn from it.
  import { canRead } from '../../lib/claude'
  import { date } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { Asking, logName, logState, readLog, record, writeWaiting, type LogEntry, type OutlookState, type TrackRecord } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import { desktop } from '../../lib/files'
  import ExternalLink from '../ExternalLink.svelte'

  let { state: s }: { state: OutlookState } = $props()
  let log = $state.raw<TrackRecord | null>(null)
  let loaded = $state(false)
  let error = $state('')
  $effect(() => {
    void logState.version
    void app.snapshot
    readLog()
      .then((x) => ((log = x), (error = '')))
      .catch((e: unknown) => (error = e instanceof Error ? e.message : String(e)))
      .finally(() => (loaded = true))
  })
  const all = $derived((log?.entries ?? []).filter((e) => e.kind === 'prediction' && e.scored !== false))
  const due = $derived(all.filter((e) => log?.record.due.includes(e.id)))
  let show = $state<'all' | 'yes' | 'no' | 'open'>('all')
  const stateOf = (e: LogEntry) => log?.record.states[e.id] ?? 'open'
  const list = $derived([...all].reverse().filter((e) => show === 'all' || stateOf(e) === show || (show === 'open' && stateOf(e) === 'due')))
  let opened = $state('')
  const d = $derived(list.find((e) => e.id === opened) ?? list[0])
  const points = (n: number) => `${n < 0 ? '−' : '+'}${Math.abs(n)}`

  // --- Settling: the person confirms every outcome ---
  const asking = new Asking()
  let found = $state<Record<string, { result: string; evidence: string; url: string }>>({})
  async function settle(e: LogEntry, result: 'yes' | 'no' | 'void'): Promise<void> {
    const price = log?.by_prices[e.id]
    const evidence = found[e.id]?.evidence ?? (price ? `${price.symbol} ${price.change}%${price.versus ? `, ${price.versus} ${price.versus_change}%` : ''}` : '')
    await record('outcome', { prediction: e.id, result, evidence, url: found[e.id]?.url ?? '' })
  }
  async function lookUp(e: LogEntry): Promise<void> {
    await asking.run(async (one) => {
      const [x] = await one<{ id: string; result: string; evidence: string; url: string }[]>('settle', { predictions: [{ id: e.id, question: e.question, rule: e.rule, settles: e.settles }] })
      found[e.id] = x ?? { result: 'unclear', evidence: '', url: '' }
    })
  }

  // --- Learning ---
  let ideas = $state<{ text: string; why: string; entries: string[] }[] | null>(null)
  async function learn(): Promise<void> {
    await asking.run(async (one) => (ideas = await one('improve', { entries: log?.entries ?? [] })))
  }
  async function accept(idea: { text: string; why: string; entries: string[] }): Promise<void> {
    try {
      await app.outlookWrite('accept_instruction', idea)
      ideas = ideas?.filter((x) => x !== idea) ?? null
      await record('instructions', { number: s.instructions.find((i) => i.active)?.number, text: idea.text, why: idea.why, entries: idea.entries })
    } catch (e) {
      asking.error = e instanceof Error ? e.message : String(e)
    }
  }
  async function use(number: number): Promise<void> {
    await app.outlookWrite('use_instructions', { number })
    await record('instructions', { number, text: s.instructions.find((i) => i.number === number)?.text ?? '', why: '', entries: [] })
  }
  const word = (e: LogEntry) => t(`ol.state.${stateOf(e)}`)
</script>

{#if logState.problem}
  <div class="notice" role="alert">
    {#if logState.problem === 'unsaved'}{t('ol.log.unsaved')}{:else}<strong>{t('ol.log.failed')}</strong> {logState.detail}{/if}
    {#if logState.problem === 'failed' && logState.waiting.length}<button class="btn ghost" onclick={() => writeWaiting()}>{t('ol.log.again')}</button>{/if}
  </div>
{/if}

{#if !desktop}<section class="card"><h2>{t('ol.tab.record')}</h2><p>{t('ol.log.desktop')}</p></section>
{:else if !s.log.on && !log}
  <section class="card"><h2>{t('ol.log.offTitle')}</h2><p>{t('ol.log.offWhy')}</p><div><button class="btn" onclick={() => (app.view = 'settings')}>{t('ol.log.open')}</button></div></section>
{:else if !log}
  {#if loaded}<section class="card"><h2>{t('ol.log.noneTitle')}</h2><p>{t('ol.log.none', { name: logName() })}</p></section>{/if}
{:else}
  <section class="hero" aria-labelledby="score-title">
    {#if log.record.score}
      {@const r = log.record.score}
      <div>
        <h2 id="score-title">{t(r.claude < r.history - 0.005 ? 'ol.rec.better' : r.claude > r.history + 0.005 ? 'ol.rec.worse' : 'ol.rec.level')}</h2>
        <p>{t('ol.rec.right', { n: log.record.settled, right: r.right, expected: r.expected })}</p>
      </div>
      <dl><dt>{t('ol.rec.claude')}</dt><dd class="num">{r.claude.toFixed(2)}</dd><dt>{t('ol.rec.history')}</dt><dd class="num">{r.history.toFixed(2)}</dd><dt>{t('ol.rec.even')}</dt><dd class="num">{r.even.toFixed(2)}</dd></dl>
    {:else}<div><h2 id="score-title">{t('ol.rec.early')}</h2><p>{t('ol.rec.earlyWhy', { n: log.record.settled, enough: log.record.enough })}</p></div>{/if}
  </section>

  {#if due.length}
    <section class="card" aria-labelledby="due-title">
      <h2 id="due-title">{t('ol.due')}</h2>
      <p class="muted">{t('ol.dueHint')}</p>
      {#each due as e (e.id)}
        {@const price = log.by_prices[e.id]}
        {@const got = found[e.id]}
        <article>
          <strong>{e.question}</strong>
          <p>{t('ol.said', { n: e.chance ?? 0 })} {e.rule}</p>
          {#if price}<p>{t('ol.byPrices', { symbol: price.symbol, change: price.change })}{#if price.versus} {price.versus}: {price.versus_change}%.{/if} <strong>{t(`ol.state.${price.result}`)}.</strong></p>
          {:else if got}<p><strong>{got.result === 'unclear' ? t('ol.unclear') : t(`ol.state.${got.result as 'yes'}`)}.</strong> {got.evidence} {#if got.url}<ExternalLink href={got.url} />{/if}</p>
          {:else if canRead() && s.consent}
            <details><summary>{t('ol.lookEnd')}</summary><p class="muted small">{t('ol.lookup.only')}</p><p class="num text">{e.question}<br />{e.rule}<br />{e.settles}</p><button class="btn" disabled={asking.busy} onclick={() => lookUp(e)}>{asking.busy ? t('ol.thinking') : t('ol.lookup.send')}</button></details>
          {/if}
          <div class="row" role="group" aria-label={e.question}>
            <button class="btn ghost" onclick={() => settle(e, 'yes')}>{t('ol.state.yes')}</button><button class="btn ghost" onclick={() => settle(e, 'no')}>{t('ol.state.no')}</button><button class="btn ghost" onclick={() => settle(e, 'void')}>{t('ol.state.void')}</button>
          </div>
        </article>
      {/each}
    </section>
  {/if}

  {#if log.record.score}
    <section class="card" aria-labelledby="cal-title">
      <h2 id="cal-title">{t('ol.cal')}</h2>
      <p class="muted">{t('ol.calHint')}</p>
      <div class="table-wrap"><table>
        <thead><tr><th scope="col">{t('ol.cal.said')}</th><th scope="col" class="right">{t('ol.predictionsShort')}</th><th scope="col" class="right">{t('ol.cal.should')}</th><th scope="col" class="right">{t('ol.state.yes')}</th></tr></thead>
        <tbody>{#each log.record.score.groups as g (g.from)}<tr><td>{g.from === 90 ? t('ol.cal.top') : `${g.from}–${g.from + 9}%`}</td><td class="right num">{g.count}</td><td class="right num">{g.count ? g.expected : '—'}</td><td class="right num"><strong>{g.count ? g.came_true : '—'}</strong></td></tr>{/each}</tbody>
      </table></div>
    </section>
  {/if}

  <section class="card" aria-labelledby="all-title">
    <h2 id="all-title">{t('ol.reasoned')}</h2>
    <div class="row" role="group" aria-label={t('ol.reasoned')}>
      {#each [['all', 'ol.all'], ['yes', 'ol.state.yes'], ['no', 'ol.state.no'], ['open', 'ol.state.open']] as const as [id, key] (id)}<button class="chip" aria-pressed={show === id} onclick={() => (show = id)}>{t(key)}</button>{/each}
    </div>
    {#if log.skipped}<p class="muted small">{t('ol.log.skipped', { n: log.skipped })}</p>{/if}
    {#if d}
      <div class="split">
        <div class="list">{#each list.slice(0, 100) as e (e.id)}<button type="button" aria-pressed={d.id === e.id} onclick={() => (opened = e.id)}><strong class="num">{Math.round(e.chance ?? 0)}%</strong><span>{e.question}<br /><span class="muted small">{[word(e), e.settles && t('ol.settles', { date: date(e.settles) })].filter(Boolean).join(' · ')}</span></span></button>{/each}</div>
        <div class="detail" aria-live="polite">
          <h3>{d.question}</h3>
          <p class="muted small">{[word(d), d.model, d.instructions].filter(Boolean).join(' · ')}</p>
          <ol>
            <li><span>{d.start_from_record ? d.start_why || t('ol.fromRecord') : t('ol.noRecord')}</span><span class="num">{d.start}%</span></li>
            {#each d.adjustments ?? [] as a, i (i)}<li><span>{a.why === 'little data' ? t('ol.littleData') : a.why}</span><span class="num">{points(a.points)}</span></li>{/each}
            <li class="sum"><span>{t('ol.chance')}</span><span class="num">{d.chance}%</span></li>
          </ol>
          {#if d.rule}<h4>{t('ol.rule')}</h4><p>{d.rule}</p>{/if}
          {#if d.read?.length}<h4>{t('ol.read')}</h4>{#each d.read as f (f.id)}<p>{f.text} <ExternalLink href={f.url} /></p>{/each}{/if}
          {#if d.against?.length}<h4>{t('ol.against')}</h4>{#each d.against as a, i (i)}<p>{a}</p>{/each}{/if}
          {#if d.change_mind}<h4>{t('ol.changeMind')}</h4><p>{d.change_mind}</p>{/if}
          <details><summary>{t('ol.showLine')}</summary><pre>{JSON.stringify(d)}</pre></details>
        </div>
      </div>
    {:else}<p>{t('ol.noneShown')}</p>{/if}
  </section>

  <section class="card" aria-labelledby="learn-title">
    <h2 id="learn-title">{t('ol.learn')}</h2>
    <p class="muted">{t('ol.learnHint')}</p>
    {#if log.record.settled < log.record.enough}<p>{t('ol.learnEarly')}</p>
    {:else if canRead() && s.consent && !ideas}<div><button class="btn" disabled={asking.busy} onclick={learn}>{asking.busy ? t('ol.thinking') : t('ol.learnAsk')}</button></div>{/if}
    {#if ideas}
      {#each ideas as x (x.text)}<article><strong>{x.text}</strong><p>{x.why}</p><p class="muted small">{t('ol.basedOn', { n: x.entries.length })}</p><div><button class="btn" onclick={() => accept(x)}>{t('ol.learnUse')}</button></div></article>
      {:else}<p>{t('ol.learnNone')}</p>{/each}
    {/if}
    {#each [...s.instructions].reverse() as i (i.number)}
      <article class="row between"><div><strong>{t('ol.version', { n: i.number })}: {i.change}</strong><p class="muted small">{date(i.accepted)}{i.active ? ` · ${t('ol.inUse')}` : ''}</p></div>
        {#if i.active}<button class="btn ghost" onclick={() => use(i.number - 1)}>{t('ol.goBack')}</button>{:else}<button class="btn ghost" onclick={() => use(i.number)}>{t('ol.useThis')}</button>{/if}</article>
    {/each}
  </section>
{/if}
{#if error || asking.error}<p class="error" role="alert">{error || asking.error}</p>{/if}

<style>
  .hero {
    background: var(--side);
    color: #fff;
    border-radius: 12px;
    padding: 24px;
    display: flex;
    flex-wrap: wrap;
    gap: 20px 48px;
  }
  .hero div {
    flex: 2 1 360px;
  }
  .hero h2 {
    font-size: 24px;
    line-height: 1.3;
    text-wrap: balance;
    margin-bottom: 8px;
  }
  .hero dl {
    flex: 1 1 260px;
    margin: 0;
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 10px 20px;
    align-content: start;
  }
  .hero dt {
    color: var(--side-text);
  }
  dd {
    margin: 0;
    font-weight: 600;
  }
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
    padding: 14px 0 4px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row {
    display: flex;
    flex-direction: row;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .between {
    justify-content: space-between;
  }
  .text {
    padding: 8px 10px;
    margin: 6px 0;
    border-radius: 6px;
    background: var(--surface-2);
    font-size: 14px;
  }
  .chip {
    min-height: 44px;
    padding: 0 14px;
    border-radius: 22px;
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
  }
  .split {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 20px;
    align-items: start;
  }
  .list {
    max-height: 640px;
    overflow-y: auto;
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
    min-width: 0;
  }
  ol {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    font-size: 14px;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .sum {
    font-weight: 600;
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
  pre {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 12px;
  }
  .small {
    font-size: 13px;
  }
</style>
