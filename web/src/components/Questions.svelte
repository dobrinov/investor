<script lang="ts">
  // Questions from the CFO, each answered on its own: pick a choice or write
  // an answer, skip what you do not know yet, and send them all at once.
  import { t } from '../lib/i18n.svelte'
  import type { Question } from '../lib/markdown'

  // `waiting`: the CFO is still working; answers go out once it finishes.
  let { questions, waiting = false, onsend }: { questions: Question[]; waiting?: boolean; onsend: (text: string) => void } = $props()

  let answers = $state<string[]>([])
  let sent = $state(false)
  const answered = $derived(answers.filter((a) => a?.trim()).length)

  function send(): void {
    const lines = questions.flatMap((q, i) => (answers[i]?.trim() ? [`${i + 1}. ${q.question}\n→ ${answers[i].trim()}`] : []))
    if (!lines.length) return
    sent = true
    onsend(`${t('cfo.answer.intro')}\n${lines.join('\n')}`)
  }
</script>

<form class="questions" onsubmit={(e) => (e.preventDefault(), send())}>
  {#each questions as q, i (i)}
    <fieldset class="q" disabled={sent}>
      <legend><span class="n">{i + 1}</span>{q.question}</legend>
      {#if q.options.length}
        <div class="options" role="group" aria-label={q.question}>
          {#each q.options as o (o)}
            <button type="button" class="chip" class:on={answers[i] === o} aria-pressed={answers[i] === o} onclick={() => (answers[i] = answers[i] === o ? '' : o)}>{o}</button>
          {/each}
        </div>
      {/if}
      <input class="input" aria-label={t('cfo.answer.for', { n: i + 1 })} placeholder={q.options.length ? t('cfo.answer.other') : t('cfo.answer.placeholder')} bind:value={answers[i]} />
    </fieldset>
  {/each}
  {#if sent}
    <p class="muted small" role="status">{waiting ? t('cfo.answer.queued') : t('cfo.answer.sent')}</p>
  {:else}
    <div class="send">
      <span class="muted small">{t('cfo.answer.count', { done: answered, total: questions.length })}</span>
      <button class="btn" disabled={!answered}>{t('cfo.answer.send')}</button>
    </div>
  {/if}
</form>

<style>
  .questions {
    display: grid;
    gap: 10px;
    margin: 8px 0 4px;
    white-space: normal;
  }
  .q {
    margin: 0;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--surface, #fff);
    display: grid;
    gap: 8px;
  }
  .q:disabled {
    opacity: 0.7;
  }
  legend {
    float: left;
    width: 100%;
    padding: 0;
    font-weight: 600;
  }
  .n {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    margin-right: 8px;
    border-radius: 50%;
    background: var(--accent-tint);
    color: var(--accent-strong);
    font-size: 12px;
  }
  .options {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 5px 12px;
    background: none;
    font: inherit;
    font-size: 14px;
    cursor: pointer;
  }
  .chip.on {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-strong);
    font-weight: 600;
  }
  .send {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
  }
</style>
