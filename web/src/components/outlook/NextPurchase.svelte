<script lang="ts">
  // Where the money added each month goes next. The app works this out from
  // the suggested shares; the amount is never sent to Claude.
  import { date, decimal, month, whole } from '../../lib/format'
  import { i18n, t } from '../../lib/i18n.svelte'
  import { savePlan } from '../../lib/investments'
  import { nameOf, pct, record, type Outlook, type OutlookState } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'
  import Ask from './Ask.svelte'

  let { state: s, outlook: o }: { state: OutlookState; outlook: Outlook } = $props()
  const base = $derived(app.snapshot?.settings.base_currency ?? 'EUR')
  const next = $derived(s.next?.months[0])
  const why = $derived(o.suggestions.find((x) => x.symbol === next?.symbol))
  const full = (symbol: string) => o.suggestions.find((x) => x.symbol === symbol)?.name || s.holdings.find((h) => h.symbol === symbol)?.name || ''
  const capital = (text: string) => text.charAt(0).toLocaleUpperCase(i18n.lang) + text.slice(1)
  const mix = $derived(new Intl.ListFormat(i18n.lang).format([...(s.next?.after ?? [])].sort((a, b) => b.share - a.share).map((a) => `${pct(a.share)} ${nameOf(a.symbol)}`)))

  let error = $state('')
  let added = $state('')
  async function setMonthly(e: Event): Promise<void> {
    error = added = ''
    const typed = (e.currentTarget as HTMLInputElement).value
    try {
      await app.outlookWrite('set_monthly', { amount: decimal(typed) || '0' })
    } catch (x) {
      error = x instanceof Error ? x.message : String(x)
    }
  }
  async function add(): Promise<void> {
    if (!next) return
    error = ''
    try {
      const broker = s.holdings.find((h) => h.symbol === next.symbol)?.broker || s.holdings.find((h) => h.broker)?.broker || ''
      const step = { id: '', side: 'buy' as const, broker, symbol: next.symbol, name: full(next.symbol), amount: next.amount.toFixed(2), currency: base, note: '', checked: false }
      const plan = await savePlan({ name: `${capital(month(next.month.slice(0, 7)))}: ${next.symbol}`, note: t('ol.plan.name', { date: date(o.made) }), steps: [step] })
      await record('accepted', { outlook: o.id, symbols: [next.symbol], plan: plan.id })
      added = next.symbol
    } catch (x) {
      error = x instanceof Error ? x.message : String(x)
    }
  }
</script>

<section class="card" aria-labelledby="next-title">
  <div class="cols">
    <div class="say">
      <h2 id="next-title">{t('ol.nextBuy')}</h2>
      <label for="monthly">{t('ol.monthly')}</label>
      <div class="amount"><input id="monthly" class="input num" inputmode="decimal" value={s.monthly || ''} onchange={setMonthly} /><span>{base}</span></div>
      {#if next}
        <p class="big">{t(next.symbol ? 'ol.nextPut' : 'ol.nextKeep', { month: capital(month(next.month.slice(0, 7))), amount: whole(next.amount, base), name: next.symbol })}</p>
        {#if why?.why && next.symbol}<p><strong>{t('ol.nextWhy', { name: next.symbol })}</strong> {why.why}</p>{/if}
        <p class="muted">{t('ol.nextRule')} {t('ol.nextFalls')}</p>
        <div class="actions">
          {#if next.symbol}
            <button class="btn" onclick={add} disabled={o.stale}>{t('ol.plan.one')}</button>
            {#key next.symbol}<Ask about="holding:{next.symbol}" label={t('ol.nextBuy')} outlook={o} />{/key}
          {/if}
          <span class="muted small" role="status">{added ? t('ol.plan.added', { names: added }) : ''}</span>
          {#if added}<button class="btn ghost" onclick={() => (app.view = 'trade')}>{t('pos.move.openTrade')}</button>{/if}
        </div>
      {:else}<p>{t('ol.nextEmpty')}</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
    {#if s.next}
      <div class="list">
        <h3>{t('ol.nextMonths')}</h3>
        <ol>
          {#each s.next.months as m (m.month)}<li><span class="muted">{capital(month(m.month.slice(0, 7)))}</span><span class="name"><strong>{nameOf(m.symbol)}</strong>{#if full(m.symbol)}<br /><span class="muted small">{full(m.symbol)}</span>{/if}</span><span class="num">{whole(m.amount, base)}</span></li>{/each}
        </ol>
        <p>{t('ol.nextAfter', { mix })}</p>
      </div>
    {/if}
  </div>
  {#if s.bank > 0}
    <div class="bank">
      <p class="muted small">{t('pos.bankApart', { amount: whole(s.bank, base) })}</p>
      {#if o.bank_idea}
        <p class="small"><strong>{t('ol.bankIdea', { percent: pct(o.bank_idea.part), amount: whole((s.bank * o.bank_idea.part) / 10000, base), name: o.bank_idea.symbol })}</strong> {o.bank_idea.why}</p>
        <Ask about="bank:{o.bank_idea.symbol}" label={o.bank_idea.symbol} outlook={o} />
      {/if}
    </div>
  {/if}
</section>

<style>
  section,
  .say,
  .bank {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 24px 48px;
    align-items: start;
  }
  h2 {
    font-size: 20px;
  }
  h3 {
    font-size: 16px;
    margin-bottom: 4px;
  }
  p {
    margin: 0;
    max-width: 70ch;
  }
  label {
    font-weight: 600;
  }
  .amount {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: -6px;
  }
  .amount input {
    width: 150px;
    font: 600 18px var(--mono);
  }
  .big {
    font-size: 21px;
    font-weight: 600;
    line-height: 1.35;
    text-wrap: balance;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .actions :global(.ask:has(.panel)) {
    flex-basis: 100%;
  }
  ol {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
  }
  li {
    display: flex;
    gap: 16px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line-soft);
  }
  li > .muted {
    flex: 0 0 96px;
  }
  .name {
    flex: 1 1 0;
    min-width: 0;
  }
  .bank {
    align-items: flex-start;
    border-top: 1px solid var(--line-soft);
    padding-top: 12px;
    gap: 6px;
  }
  .small {
    font-size: 13px;
  }
</style>
