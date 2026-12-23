<script lang="ts">
  // A question to Claude about one part of the outlook. The answer stays with
  // that part. A web lookup sends only its own text, after a yes.
  import { canRead } from '../../lib/claude'
  import { t } from '../../lib/i18n.svelte'
  import { Asking, record, type Outlook } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import ExternalLink from '../ExternalLink.svelte'

  let { about, label, outlook }: { about: string; label: string; outlook: Outlook } = $props()
  let open = $state(false)
  let question = $state('')
  let lookup = $state('')
  const asking = new Asking()
  const talks = $derived(outlook.talks.filter((x) => x.about === about))

  async function keep(q: string, answer: string, url = ''): Promise<void> {
    await app.outlookWrite('talk', { about, question: q, answer, url })
    await record('talk', { about, question: q, answer, url })
  }
  async function ask(e: Event): Promise<void> {
    e.preventDefault()
    const q = question.trim()
    if (!q) return
    lookup = ''
    await asking.run(async (one) => {
      const a = await one<{ answer: string; look_up: string }>('ask', { about, question: q })
      await keep(q, a.answer)
      question = ''
      lookup = a.look_up
    })
  }
  async function look(): Promise<void> {
    const q = lookup
    await asking.run(async (one) => {
      const a = await one<{ answer: string; url: string }>('look_up', { question: q })
      await keep(q, a.answer, a.url)
      lookup = ''
    })
  }
</script>

<div class="ask">
  <button type="button" class="btn ghost" aria-expanded={open} aria-label={t('ol.ask.about', { what: label })} onclick={() => (open = !open)}>{talks.length ? t('ol.ask.more', { n: talks.length }) : t('ol.ask')}</button>
  {#if open}
    <div class="panel">
      <div aria-live="polite">
        {#each talks as x, i (i)}
          <p class="q">{x.question}</p>
          <p>{x.answer} {#if x.url}<ExternalLink href={x.url} />{/if}</p>
        {/each}
      </div>
      {#if lookup}
        <div class="look">
          <strong>{t('ol.lookup.title')}</strong>
          <p class="muted">{t('ol.lookup.only')}</p>
          <p class="num text">{lookup}</p>
          <div class="row"><button class="btn" onclick={look} disabled={asking.busy}>{t('ol.lookup.send')}</button><button class="btn ghost" onclick={() => (lookup = '')}>{t('ol.lookup.no')}</button></div>
        </div>
      {/if}
      {#if canRead()}
        <form onsubmit={ask}>
          <label class="field">{t('ol.ask.yours')}<input class="input" type="text" maxlength="1000" bind:value={question} /></label>
          {#if asking.busy}<button type="button" class="btn ghost" onclick={() => asking.stop()}>{t('ol.stop')}</button>{:else}<button class="btn">{t('ol.ask.send')}</button>{/if}
        </form>
        <p class="muted small">{asking.busy ? t('ol.thinking') : t('ol.ask.typed')}</p>
      {:else}<p class="muted small">{t('ol.needsClaude')}</p>{/if}
      {#if asking.error}<p class="error" role="alert">{asking.error}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .panel {
    margin-top: 10px;
    padding: 14px 16px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--accent-soft);
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: left;
  }
  p {
    margin: 0;
    max-width: 74ch;
  }
  .q {
    font-weight: 600;
    margin-top: 8px;
  }
  .look {
    padding: 12px 14px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .text {
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--surface-2);
    font-size: 14px;
  }
  form,
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 10px;
  }
  form .field {
    flex: 1 1 240px;
    min-width: 0;
  }
  .small {
    font-size: 13px;
  }
</style>
