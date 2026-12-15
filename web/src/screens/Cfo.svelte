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
    chat?.scrollIntoView({ behavior: 'smooth', block: 'end' })
    await running
  }

  const provider = $derived(settings?.kind === 'claude_code' ? 'Anthropic (Claude Code)' : settings?.kind === 'anthropic' ? 'Anthropic' : settings?.kind === 'openai' ? new URL(settings.url).host : '')
  const toolName = (name: string) => (translates(`assistant.tool.${name}`) ? t(`assistant.tool.${name}` as 'assistant.tool.portfolio') : name.replaceAll('_', ' '))

  /** Plain text with **bold** and "- " bullets; everything is escaped first. */
  const render = markdown
  const hasTable = (text: string) => /^\s*\|.*\|\s*$/m.test(text) && /\|\s*:?-{2,}/.test(text)

  let seen = $state('')

  // Tools the CFO only read are shown together as small labels, one row for
  // each run of them, so the answers stay in front.
  type Shown = { kind: 'reads'; names: string[] } | Bubble
  const shown = $derived.by((): Shown[] => {
    const out: Shown[] = []
    for (const b of (cfo.conversation?.bubbles ?? []) as Bubble[]) {
      const last = out.at(-1)
      if (b.kind === 'read') {
        if (last?.kind === 'reads') {
          if (!last.names.includes(b.name)) last.names.push(b.name)
        } else out.push({ kind: 'reads', names: [b.name] })
      } else out.push(b)
    }
    return out
  })
  const time = (d: Date) => d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })

  // Work the CFO offers to do, found by the app itself: prices a week old or
  // missing, as on the Overview. The model asks for the figures and every
  // change waits for approval.
  const today = new Date().toISOString().slice(0, 10)
  const lookUp = $derived(canLookUp(settings))
  const old = $derived(
    [...new Set((app.snapshot?.valuations ?? []).filter((v) => v.broker !== 'PHYSICAL' && (!v.quote || (Date.parse(today) - Date.parse(v.quote.date)) / 86_400_000 > 7)).map((v) => v.symbol))].join(', '),
  )
</script>

<header class="page-head">
  <div class="title">
    <h1>{t('nav.cfo')}</h1>
    <p class="muted">{t('cfo.subtitle')}</p>
  </div>
  {#if available && settings}
    <span class="status" title={settings.kind === 'local' ? t('cfo.local') : t('cfo.cloud', { provider })}><i></i>{settings.model}{lookUp ? ` · ${t('cfo.canLookUp')}` : ''}</span>
  {/if}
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
  <div class="cfo">
    <section class="card convo" aria-labelledby="chat-title" bind:this={chat}>
      <h2 id="chat-title" class="sr-only">{t('cfo.chat')}</h2>
      {#if cfo.error}<p class="error" role="alert">{cfo.error}</p>{/if}

      {#if cfo.busy && !cfo.briefing}
        <p class="muted thinking">{t('cfo.reading')}</p>
      {/if}

      {#if cfo.briefing && (cfo.briefing.text || cfo.briefing.charts.length)}
        {@const b = cfo.briefing}
        <article class="bubble assistant wide" aria-label={t('cfo.briefing')}>
          {#if b.text}
            {#each parts(b.text) as part, j (j)}
              {#if part.kind === 'chart'}<Figure figure={part.figure} />{:else if part.kind === 'text'}<div class="answer">{@html render(part.text)}</div>{/if}
            {/each}
          {/if}
          {#if b.charts.length}
            <section class="charts" aria-label={t('cfo.charts')}>
              {#each b.charts as f, i (i)}<Figure figure={f} />{/each}
            </section>
          {/if}
        </article>
      {/if}

      {#if cfo.conversation}
        <div class="bubbles" aria-live="polite">
          {#each shown as item, i (i)}
            {#if item.kind === 'reads'}
              <div class="reads">
                {#each item.names as name (name)}<span class="tool">{t('assistant.looked', { what: toolName(name) })}</span>{/each}
              </div>
            {:else if item.kind === 'user'}
              <p class="bubble user">{item.text}</p>
            {:else if item.kind === 'assistant'}
              {@const pieces = parts(item.text)}
              <div class="bubble assistant" class:wide={pieces.some((p) => p.kind !== 'text') || hasTable(item.text)}>
                {#each pieces as part, j (j)}
                  {#if part.kind === 'chart'}<Figure figure={part.figure} />{:else if part.kind === 'questions'}<Questions questions={part.questions} waiting={cfo.conversation.busy} onsend={(text) => ask(text)} />{:else if part.kind === 'options'}<PlanOptions block={part.options} onchosen={(text) => ask(text)} />{:else}<div class="answer">{@html render(part.text)}</div>{/if}
                {/each}
              </div>
            {:else if item.kind === 'write'}
              <div class="approve" class:waiting={item.state === 'waiting'}>
                <strong>{toolName(item.name)}</strong>
                <ChangeArgs args={item.args} />
                {#if item.state === 'waiting'}
                  <p class="small">{t('assistant.approveHint')}</p>
                  <div class="row">
                    <button class="btn" onclick={() => cfo.conversation!.decide(true)}>{t('assistant.approve')}</button>
                    <button class="btn ghost" onclick={() => cfo.conversation!.decide(false)}>{t('assistant.decline')}</button>
                  </div>
                {:else}
                  <p class="small">{t(`assistant.state.${item.state}`)}{item.note ? `: ${item.note}` : ''}</p>
                {/if}
              </div>
            {:else if item.kind === 'error'}
              <p class="error">{item.text}</p>
            {/if}
          {/each}
          {#if cfo.conversation.busy && !cfo.conversation.bubbles.some((x) => x.kind === 'write' && x.state === 'waiting')}<p class="read muted thinking">{t('assistant.thinking')}</p>{/if}
          {#each cfo.conversation.queued as q, i (i)}<p class="bubble user queued" title={t('cfo.answer.queued')}>{q}</p>{/each}
        </div>
      {:else if !cfo.briefing && !cfo.busy}
        <p class="muted empty">{t('cfo.empty')}</p>
      {/if}

      <form class="compose" onsubmit={(e) => (e.preventDefault(), ask())}>
        <label class="sr-only" for="cfo-ask">{t('cfo.placeholder')}</label>
        <textarea
          id="cfo-ask"
          rows="1"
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

    <aside class="rail" aria-label={t('cfo.briefing')}>
      <section class="card side" aria-labelledby="brief-title">
        <div class="side-head">
          <h2 id="brief-title">{t('cfo.briefing')}</h2>
          {#if cfo.at}<span class="muted small">{time(cfo.at)}</span>{/if}
        </div>
        {#if cfo.briefing}
          {@const b = cfo.briefing}
          {#if !b.text}
            <h3 class="headline">{b.headline}</h3>
            {#if b.summary}<p class="small">{b.summary}</p>{/if}
          {/if}
          {#if b.actions.length}
            <h3 class="sr-only">{t('cfo.actions')}</h3>
            <ol class="actions">
              {#each b.actions as a, i (i)}
                <li>
                  <span class="pill priority {a.priority}">{t(`cfo.priority.${a.priority}`)}</span>
                  <div>
                    <h4 class="action-title">{a.title}</h4>
                    {#if a.why}<p class="small muted">{a.why}</p>{/if}
                    {#if a.impact}<p class="small"><strong>{t('cfo.impact')}:</strong> {a.impact}</p>{/if}
                    <div class="row wrap">
                      {#if a.offer}<button class="link" onclick={() => ask(a.offer)} disabled={cfo.conversation?.busy}>{t('cfo.doIt')}</button>{/if}
                      <button class="link" onclick={() => ask(t('cfo.askAbout', { title: a.title }))}>{t('cfo.ask')}</button>
                    </div>
                  </div>
                </li>
              {/each}
            </ol>
          {/if}
          {#if b.watch.length}
            <h3 class="minor">{t('cfo.watch')}</h3>
            <ul class="plain">{#each b.watch as w, i (i)}<li>{w}</li>{/each}</ul>
          {/if}
        {:else if !cfo.busy}
          <p class="small muted">{t('cfo.briefingEmpty')}</p>
        {/if}
        <p class="muted small">{t('cfo.model', { model: settings.model })}. {settings.kind === 'local' ? t('cfo.local') : t('cfo.cloud', { provider })}</p>
        <button class="btn ghost" onclick={() => cfo.brief()} disabled={cfo.busy}>{cfo.busy ? t('cfo.reading') : cfo.briefing ? t('cfo.again') : t('cfo.brief')}</button>
      </section>

      {#if cfo.briefing?.risks.length}
        <section class="card side" aria-labelledby="risks-title">
          <h2 id="risks-title">{t('cfo.risks')}</h2>
          <ul class="risks">
            {#each cfo.briefing.risks as r, i (i)}
              <li>
                <span class="pill level {r.level}">{t(`cfo.risk.${r.level}`)}</span>
                <div>
                  <strong>{r.area}</strong>
                  {#if r.summary}<p class="small">{r.summary}</p>{/if}
                  {#if r.action}<p class="small muted">{r.action}</p>{/if}
                </div>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      <section class="card side" aria-labelledby="offers-title">
        <h2 id="offers-title">{t('cfo.offers')}</h2>
        {#if old}
          <div class="offer">
            <p class="small">{lookUp ? t('cfo.offer.fetch', { symbols: old }) : t('cfo.offer.prices', { symbols: old })}</p>
            <button class="btn" onclick={() => ask(lookUp ? t('cfo.offer.fetchAsk') : t('cfo.offer.pricesAsk', { symbols: old }))} disabled={cfo.conversation?.busy}>{lookUp ? t('cfo.offer.fetchButton') : t('cfo.offer.pricesButton')}</button>
          </div>
        {/if}
        <div class="stack">
          {#if lookUp && !old}<button class="btn ghost" onclick={() => ask(t('cfo.offer.fetchAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.fetchButton')}</button>{/if}
          <button class="btn ghost" onclick={() => ask(t('cfo.offer.tradeAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.trade')}</button>
          <button class="btn ghost" onclick={() => ask(t('cfo.offer.riskAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.risk')}</button>
          <button class="btn ghost" onclick={() => ask(t('cfo.offer.moneyAsk'))} disabled={cfo.conversation?.busy}>{t('cfo.offer.money')}</button>
        </div>
        {#if cfo.briefing?.questions.length}
          <h3 class="minor">{t('cfo.questions')}</h3>
          <ul class="plain">
            {#each cfo.briefing.questions as q, i (i)}<li><button class="link" onclick={() => ask(q)}>{q}</button></li>{/each}
          </ul>
        {/if}
      </section>

      <details class="card side seen" ontoggle={(e) => (e.currentTarget.open ? (seen = JSON.stringify(JSON.parse(picture()), null, 2)) : null)}>
        <summary>{t('cfo.seen')}</summary>
        <p class="muted small">{t('cfo.seenHint')}</p>
        <pre>{seen}</pre>
      </details>
    </aside>
  </div>
{/if}

<p class="muted small">{t('cfo.disclaimer')}</p>

<style>
  .page-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }
  .title {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-right: auto;
  }
  h1 {
    font-size: 26px;
  }
  header p,
  .intro p,
  .side p,
  .offer p {
    margin: 0;
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 999px;
    background: var(--surface);
    border: 1px solid var(--line);
    font-size: 13px;
    color: var(--ink-2);
  }
  .status i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--gain);
  }
  .intro {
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
    line-height: 1.5;
  }
  .cfo {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 20px;
    align-items: start;
  }
  .convo {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px 20px 0;
    min-height: 420px;
  }
  .empty {
    margin: 0;
    padding: 24px 0;
  }
  .rail {
    display: flex;
    flex-direction: column;
    gap: 16px;
    position: sticky;
    top: 72px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .side h2 {
    font-size: 16px;
  }
  .side-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }
  .headline {
    font-size: 15px;
    line-height: 1.4;
  }
  .action-title {
    margin: 0;
    font-size: 14px;
  }
  .side .btn {
    align-self: stretch;
  }
  .minor {
    font-size: 13px;
    color: var(--muted);
    margin-top: 4px;
  }
  .actions,
  .risks {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .actions li,
  .risks li {
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr);
    gap: 10px;
    align-items: start;
    font-size: 14px;
  }
  .actions p,
  .risks p {
    margin: 2px 0 0;
  }
  .actions .row {
    margin-top: 4px;
    gap: 12px;
  }
  .plain {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 6px;
    font-size: 14px;
    line-height: 1.45;
  }
  .pill {
    justify-self: start;
  }
  .level.high,
  .priority.now {
    background: var(--warn-tint);
    color: var(--warn-ink);
  }
  .level.medium,
  .priority.soon {
    background: var(--accent-tint);
    color: var(--accent-strong);
  }
  .level.low,
  .priority.later {
    background: var(--line-soft);
    color: var(--ink-2);
  }
  .stack {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .stack .btn {
    justify-content: flex-start;
    text-align: left;
    color: var(--ink);
    font-weight: 500;
  }
  .offer {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--warn-line);
    background: var(--warn-soft);
    border-radius: 10px;
  }
  .link {
    border: 0;
    padding: 0;
    background: none;
    color: var(--accent);
    font: 500 13px var(--sans);
    text-align: left;
    cursor: pointer;
  }
  .plain .link {
    font-size: 14px;
    font-weight: 400;
    text-decoration: underline;
  }
  .link:hover {
    color: var(--accent-strong);
  }
  .bubbles {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .bubble {
    margin: 0;
    padding: 12px 14px;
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
  .bubble.queued {
    opacity: 0.55;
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
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 16px;
  }
  .reads {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tool {
    font-size: 12px;
    color: var(--ink-2);
    background: var(--surface-2);
    border: 1px solid var(--line-soft);
    border-radius: 999px;
    padding: 3px 10px;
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
  /* The message box stays at the bottom of the window while the
     conversation scrolls. */
  .compose {
    position: sticky;
    bottom: 0;
    margin: auto -20px 0;
    padding: 14px 20px 20px;
    display: flex;
    gap: 8px;
    background: var(--surface);
    border-top: 1px solid var(--line-soft);
    border-radius: 0 0 12px 12px;
  }
  .compose textarea {
    flex: 1;
    resize: vertical;
    min-height: 44px;
    padding: 10px 12px;
    border: 1px solid var(--field);
    border-radius: 8px;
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
    font-size: 14px;
  }
  .seen pre {
    max-height: 360px;
    overflow: auto;
    font: 12px var(--mono);
    background: var(--surface-2);
    padding: 12px;
    border-radius: 8px;
  }
  @media (max-width: 1100px) {
    .cfo {
      grid-template-columns: minmax(0, 1fr);
    }
    .rail {
      position: static;
      order: -1;
    }
  }
  @media (max-width: 720px) {
    .compose {
      bottom: calc(64px + env(safe-area-inset-bottom));
    }
  }
</style>
