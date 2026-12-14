<script lang="ts">
  // Your CFO: a briefing on the whole financial picture from an AI model on
  // this computer, then a conversation about any decision. Changes it
  // suggests wait for approval, like the assistant's.
  import { tick } from 'svelte'
  import { available, canLookUp, findLocalModels, saveSettings, type Bubble, type Found } from '../lib/assistant.svelte'
  import { cfo, picture } from '../lib/cfo.svelte'
  import { parts } from '../lib/figure'
  import Figure from '../components/Figure.svelte'
  import Questions from '../components/Questions.svelte'
  import PlanOptions from '../components/PlanOptions.svelte'
  import { markdown } from '../lib/markdown'
  import ChangeArgs from '../components/ChangeArgs.svelte'
  import { t, translates } from '../lib/i18n.svelte'
  import { app } from '../lib/state.svelte'

  let settings = $state(cfo.settings)
  let found = $state<Found[] | null>(null)
  let looking = $state(false)
  let draft = $state('')
  let chat = $state<HTMLElement>()

  async function look(): Promise<void> {
    looking = true
    found = await findLocalModels().catch(() => [])
    looking = false
  }

  function use(m: Found): void {
    saveSettings({ kind: m.kind, url: m.url, model: m.model, apiKey: '' })
    settings = cfo.settings
  }

  async function ask(text = draft): Promise<void> {
    if (!text.trim()) return
    draft = ''
    const running = cfo.ask(text)
    await tick()
    chat?.scrollIntoView({ behavior: 'smooth', block: 'start' })
    await running
  }

  const provider = $derived(settings?.kind === 'claude_code' ? 'Anthropic (Claude Code)' : settings?.kind === 'anthropic' ? 'Anthropic' : settings?.kind === 'openai' ? new URL(settings.url).host : '')
  const toolName = (name: string) => (translates(`assistant.tool.${name}`) ? t(`assistant.tool.${name}` as 'assistant.tool.portfolio') : name.replaceAll('_', ' '))

  /** Plain text with **bold** and "- " bullets; everything is escaped first. */
  const render = markdown
  const hasTable = (text: string) => /^\s*\|.*\|\s*$/m.test(text) && /\|\s*:?-{2,}/.test(text)

  let seen = $state('')

  // Work the CFO offers to do, found by the app itself: prices a week old or
  // missing, as on the Overview. The model asks for the figures and every
  // change waits for approval.
  const today = new Date().toISOString().slice(0, 10)
  const lookUp = $derived(canLookUp(settings))
  const old = $derived(
    [...new Set((app.snapshot?.valuations ?? []).filter((v) => v.broker !== 'PHYSICAL' && (!v.quote || (Date.parse(today) - Date.parse(v.quote.date)) / 86_400_000 > 7)).map((v) => v.symbol))].join(', '),
  )
</script>

<header>
  <h1>{t('nav.cfo')}</h1>
  <p class="muted">{t('cfo.subtitle')}</p>
</header>

{#if !available}
  <section class="card intro">
    <p class="lead">{t('cfo.webLead')}</p>
    <p class="muted">{t('cfo.webWhy')}</p>
    <a class="btn" href="https://dobrinov.github.io/tools/investor/#get-investor" target="_top">{t('cfo.download')}</a>
  </section>
{:else if !settings}
  <section class="card intro">
    <p class="lead">{t('cfo.setupLead')}</p>
    <div><button class="btn" onclick={look} disabled={looking}>{looking ? t('cfo.looking') : t('cfo.find')}</button></div>
    {#if found}
      {#if found.length}
        <div class="found">
          {#each found as m (m.server + m.model)}
            <button class="btn ghost" onclick={() => use(m)}>{t('cfo.use', { model: m.model })} <span class="muted">· {m.server}</span></button>
          {/each}
        </div>
      {:else}
        <p class="notice">{t('cfo.noneFound')}</p>
      {/if}
    {/if}
    <p class="muted small">{t('cfo.orCloud')}</p>
  </section>
{:else}
  <section class="card bar">
    <div class="who">
      <strong>{t('cfo.model', { model: settings.model })}</strong>
      <span class="muted small">{settings.kind === 'local' ? t('cfo.local') : t('cfo.cloud', { provider })}</span>
    </div>
    <button class="btn" onclick={() => cfo.brief()} disabled={cfo.busy}>{cfo.busy ? t('cfo.reading') : cfo.briefing ? t('cfo.again') : t('cfo.brief')}</button>
  </section>

  {#if cfo.error}<p class="error" role="alert">{cfo.error}</p>{/if}

  <section class="card offers" aria-labelledby="offers-title">
    <h2 id="offers-title">{t('cfo.offers')}</h2>
    {#if old}
      <div class="offer">
        {#if lookUp}
          <p>{t('cfo.offer.fetch', { symbols: old })}</p>
          <button class="btn" onclick={() => ask(t('cfo.offer.fetchAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.fetchButton')}</button>
        {:else}
          <p>{t('cfo.offer.prices', { symbols: old })}</p>
          <button class="btn" onclick={() => ask(t('cfo.offer.pricesAsk', { symbols: old }))} disabled={cfo.conversation?.busy}>{t('cfo.offer.pricesButton')}</button>
        {/if}
      </div>
    {/if}
    <div class="row wrap">
      {#if lookUp && !old}<button class="btn ghost" onclick={() => ask(t('cfo.offer.fetchAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.fetchButton')}</button>{/if}
      <button class="btn ghost" onclick={() => ask(t('cfo.offer.tradeAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.trade')}</button>
      <button class="btn ghost" onclick={() => ask(t('cfo.offer.riskAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.risk')}</button>
      <button class="btn ghost" onclick={() => ask(t('cfo.offer.moneyAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.money')}</button>
    </div>
  </section>

  {#if cfo.busy && !cfo.briefing}
    <section class="card"><p class="muted thinking">{t('cfo.reading')}</p></section>
  {/if}

  {#if cfo.briefing}
    {@const b = cfo.briefing}
    <section class="card briefing" aria-labelledby="brief-title">
      {#if b.text}
        <h2 id="brief-title" class="sr-only">{t('cfo.actions')}</h2>
        {#each parts(b.text) as part, j (j)}
          {#if part.kind === 'chart'}<Figure figure={part.figure} />{:else if part.kind === 'text'}<div class="text">{@html render(part.text)}</div>{/if}
        {/each}
      {:else}
        <h2 id="brief-title">{b.headline}</h2>
        {#if b.summary}<p>{b.summary}</p>{/if}
      {/if}
      {#if cfo.at}<p class="muted small">{t('cfo.asOf', { time: cfo.at.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) })}</p>{/if}
    </section>

    {#if b.charts.length}
      <section class="charts" aria-label={t('cfo.charts')}>
        {#each b.charts as f, i (i)}<Figure figure={f} />{/each}
      </section>
    {/if}

    {#if b.actions.length}
      <section aria-labelledby="actions-title">
        <h2 id="actions-title" class="section-title">{t('cfo.actions')}</h2>
        <ol class="actions">
          {#each b.actions as a, i (i)}
            <li class="card action">
              <div class="action-head">
                <span class="pill priority {a.priority}">{t(`cfo.priority.${a.priority}`)}</span>
                <h3>{a.title}</h3>
              </div>
              {#if a.why}<p>{a.why}</p>{/if}
              {#if a.impact}<p class="impact"><strong>{t('cfo.impact')}:</strong> {a.impact}</p>{/if}
              <div class="row wrap">
                {#if a.offer}<button class="btn" onclick={() => ask(a.offer)} disabled={cfo.conversation?.busy}>{t('cfo.doIt')}</button>{/if}
                <button class="btn ghost" onclick={() => ask(t('cfo.askAbout', { title: a.title }))}>{t('cfo.ask')}</button>
              </div>
            </li>
          {/each}
        </ol>
      </section>
    {/if}

    {#if b.risks.length}
      <section class="card risks" aria-labelledby="risks-title">
        <h2 id="risks-title">{t('cfo.risks')}</h2>
        <ul>
          {#each b.risks as r, i (i)}
            <li>
              <span class="pill level {r.level}">{t(`cfo.risk.${r.level}`)}</span>
              <div>
                <strong>{r.area}</strong>
                {#if r.summary}<p>{r.summary}</p>{/if}
                {#if r.action}<p class="muted small">{r.action}</p>{/if}
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if b.watch.length || b.questions.length}
      <div class="two">
        {#if b.watch.length}
          <section class="card" aria-labelledby="watch-title">
            <h2 id="watch-title">{t('cfo.watch')}</h2>
            <ul>{#each b.watch as w, i (i)}<li>{w}</li>{/each}</ul>
          </section>
        {/if}
        {#if b.questions.length}
          <section class="card" aria-labelledby="questions-title">
            <h2 id="questions-title">{t('cfo.questions')}</h2>
            <ul class="questions">
              {#each b.questions as q, i (i)}<li><button class="link" onclick={() => ask(q)}>{q}</button></li>{/each}
            </ul>
          </section>
        {/if}
      </div>
    {/if}
  {/if}

  <section class="card chat" aria-labelledby="chat-title" bind:this={chat}>
    <h2 id="chat-title">{t('cfo.chat')}</h2>
    {#if cfo.conversation}
      <div class="bubbles" aria-live="polite">
        {#each cfo.conversation.bubbles as b, i (i)}
          {@const bubble = b as Bubble}
          {#if bubble.kind === 'user'}
            <p class="bubble user">{bubble.text}</p>
          {:else if bubble.kind === 'assistant'}
            {@const shown = parts(bubble.text)}
            <div class="bubble assistant" class:wide={shown.some((p) => p.kind !== 'text') || hasTable(bubble.text)}>
              {#each shown as part, j (j)}
                {#if part.kind === 'chart'}<Figure figure={part.figure} />{:else if part.kind === 'questions'}<Questions questions={part.questions} waiting={cfo.conversation.busy} onsend={(text) => ask(text)} />{:else if part.kind === 'options'}<PlanOptions block={part.options} onchosen={(text) => ask(text)} />{:else}<div class="answer">{@html render(part.text)}</div>{/if}
              {/each}
            </div>
          {:else if bubble.kind === 'read'}
            <p class="read muted">{t('assistant.looked', { what: toolName(bubble.name) })}</p>
          {:else if bubble.kind === 'write'}
            <div class="approve" class:waiting={bubble.state === 'waiting'}>
              <strong>{toolName(bubble.name)}</strong>
              <ChangeArgs args={bubble.args} />
              {#if bubble.state === 'waiting'}
                <p class="small">{t('assistant.approveHint')}</p>
                <div class="row">
                  <button class="btn" onclick={() => cfo.conversation!.decide(true)}>{t('assistant.approve')}</button>
                  <button class="btn ghost" onclick={() => cfo.conversation!.decide(false)}>{t('assistant.decline')}</button>
                </div>
              {:else}
                <p class="small">{t(`assistant.state.${bubble.state}`)}{bubble.note ? `: ${bubble.note}` : ''}</p>
              {/if}
            </div>
          {:else}
            <p class="error">{bubble.text}</p>
          {/if}
        {/each}
        {#if cfo.conversation.busy && !cfo.conversation.bubbles.some((x) => x.kind === 'write' && x.state === 'waiting')}<p class="read muted thinking">{t('assistant.thinking')}</p>{/if}
        {#each cfo.conversation.queued as q, i (i)}<p class="bubble user queued" title={t('cfo.answer.queued')}>{q}</p>{/each}
      </div>
    {/if}
    <form class="compose" onsubmit={(e) => (e.preventDefault(), ask())}>
      <label class="sr-only" for="cfo-ask">{t('cfo.placeholder')}</label>
      <textarea
        id="cfo-ask"
        rows="2"
        bind:value={draft}
        placeholder={t('cfo.placeholder')}
        onkeydown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault()
            void ask()
          }
        }}
      ></textarea>
      <button class="btn" disabled={!draft.trim()}>{t('cfo.send')}</button>
    </form>
  </section>

  <details class="card seen" ontoggle={(e) => (e.currentTarget.open ? (seen = JSON.stringify(JSON.parse(picture()), null, 2)) : null)}>
    <summary>{t('cfo.seen')}</summary>
    <p class="muted small">{t('cfo.seenHint')}</p>
    <pre>{seen}</pre>
  </details>
{/if}

<p class="muted small">{t('cfo.disclaimer')}</p>

<style>
  .bubble.queued {
    opacity: 0.55;
  }
  header p,
  .intro p,
  .briefing p,
  .action p,
  .chat h2 {
    margin: 0;
  }
  .intro,
  .briefing,
  .chat {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .lead {
    font-size: 17px;
    font-weight: 500;
  }
  .intro .btn {
    align-self: flex-start;
  }
  .found {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .small {
    font-size: 13px;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .briefing h2 {
    margin: 0;
    font-size: 22px;
    line-height: 1.3;
  }
  .briefing p {
    font-size: 16px;
    line-height: 1.55;
  }
  .text {
    white-space: pre-wrap;
    line-height: 1.55;
  }
  .section-title {
    font-size: 18px;
    margin: 4px 0 12px;
  }
  .actions {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 16px;
  }
  .action {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .action-head {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }
  .action h3 {
    margin: 0;
    font-size: 17px;
  }
  .action p {
    line-height: 1.5;
  }
  .impact {
    font-size: 14px;
    color: var(--ink-2);
  }
  .risks ul {
    display: grid;
    gap: 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .risks li {
    display: grid;
    grid-template-columns: 84px 1fr;
    gap: 12px;
    align-items: start;
  }
  .risks p {
    margin: 2px 0 0;
  }
  .level {
    justify-self: start;
  }
  .level.high {
    background: var(--warn-tint);
    color: var(--warn-ink);
  }
  .level.medium {
    background: var(--accent-tint);
    color: var(--accent-strong);
  }
  .level.low {
    background: var(--line-soft);
    color: var(--ink-2);
  }
  .priority.now {
    background: var(--warn-tint);
    color: var(--warn-ink);
  }
  .priority.soon {
    background: var(--accent-tint);
    color: var(--accent-strong);
  }
  .priority.later {
    background: var(--line-soft);
    color: var(--ink-2);
  }
  .two {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 16px;
  }
  .two h2 {
    margin: 0 0 8px;
    font-size: 16px;
  }
  .two ul {
    margin: 0;
    padding-left: 20px;
    display: grid;
    gap: 6px;
    line-height: 1.5;
  }
  .link {
    border: 0;
    padding: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
  }
  .bubbles {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .bubble {
    margin: 0;
    padding: 10px 12px;
    border-radius: 12px;
    font-size: 15px;
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .bubble.user {
    align-self: flex-end;
    max-width: 80%;
    background: var(--accent);
    color: var(--on-accent);
  }
  .bubble.assistant {
    align-self: flex-start;
    max-width: 100%;
    background: var(--surface-2);
    display: grid;
    gap: 10px;
    white-space: normal;
  }
  .bubble.assistant.wide {
    align-self: stretch;
  }
  .bubble.assistant .answer {
    margin: 0;
    white-space: pre-wrap;
  }
  .charts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 16px;
  }
  .read {
    margin: 0;
    font-size: 12px;
  }
  .thinking {
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.4;
    }
  }
  .approve {
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 12px;
    display: grid;
    gap: 8px;
  }
  .approve.waiting {
    border-color: var(--warn-line);
    background: var(--warn-soft);
  }
  .approve :global(dl) {
    margin: 0;
    display: grid;
    gap: 2px;
    font-size: 13px;
  }
  .approve :global(dl div) {
    display: flex;
    gap: 8px;
  }
  .approve :global(dt) {
    color: var(--muted);
    min-width: 96px;
  }
  .approve :global(dd) {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .approve p {
    margin: 0;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .wrap {
    flex-wrap: wrap;
  }
  .offers {
    display: grid;
    gap: 12px;
  }
  .offers h2 {
    margin: 0;
    font-size: 16px;
  }
  .offer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--warn-line);
    background: var(--warn-soft);
    border-radius: 10px;
  }
  .offer p {
    margin: 0;
  }
  .compose {
    display: flex;
    gap: 8px;
  }
  .compose textarea {
    flex: 1;
    resize: vertical;
    min-height: 48px;
    padding: 10px 12px;
    border: 1px solid var(--field);
    border-radius: 10px;
    font: 15px var(--sans);
    color: var(--ink);
    background: var(--surface);
  }
  .compose .btn {
    align-self: flex-end;
  }
  .seen summary {
    cursor: pointer;
    font-weight: 600;
  }
  .seen pre {
    max-height: 360px;
    overflow: auto;
    font: 12px var(--mono);
    background: var(--surface-2);
    padding: 12px;
    border-radius: 8px;
  }
</style>
