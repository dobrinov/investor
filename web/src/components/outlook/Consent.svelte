<script lang="ts">
  // Exactly what each step sends to Claude, from contracts/claude-requests.md.
  // Changing the kinds of data here raises LIST_VERSION in the core.
  import { country, date } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { pct, period, type OutlookState } from '../../lib/outlook.svelte'
  import type { Snippet } from 'svelte'

  let { state: s, years, children }: { state: OutlookState; years: number; children?: Snippet } = $props()
  const x = $derived(s.sent.share)
</script>

<section class="card" aria-labelledby="sent-title">
  <h2 id="sent-title">{t('ol.sent.title')}</h2>
  <p class="muted">{t('ol.sent.why')}</p>
  <div class="two">
    <div>
      <h3>1. {t('ol.sent.read')}</h3>
      <p>{t('ol.sent.readWhy')}</p>
      <ul>
        <li><span>{t('ol.sent.today')}</span><span>{date(new Date().toISOString().slice(0, 10))}</span></li>
        <li><span>{t('ol.sent.names')}</span><span>{s.sent.names.join(', ')}</span></li>
        <li><span>{t('ol.sent.kinds')}</span></li>
      </ul>
    </div>
    <div>
      <h3>2. {t('ol.sent.advise')}</h3>
      <p>{t('ol.sent.adviseWhy')}</p>
      <ul>
        <li><span>{t('ol.sent.shares')}</span>{#if x}<span>{x.symbol} {pct(x.share, 1)}…</span>{/if}</li>
        <li><span>{t('ol.sent.bank')}</span><span>{s.bank > 0 && s.total > 0 ? `${Math.round((s.bank / s.total) * 100)}%` : t('ol.none')}</span></li>
        <li><span>{t('ol.sent.monthly')}</span></li>
        <li><span>{t('ol.sent.bought')}</span>{#if x?.bought}<span>{x.symbol} {date(x.bought)}…</span>{/if}</li>
        <li><span>{t('ol.sent.gain')}</span>{#if x?.gain != null}<span>{x.symbol} {x.gain > 0 ? '+' : ''}{x.gain}%…</span>{/if}</li>
        <li><span>{t('ol.sent.period')}</span><span>{period(years * 12)}</span></li>
        <li><span>{t('ol.sent.country')}</span><span>{country(s.sent.country)}</span></li>
        <li><span>{t('ol.sent.before')}</span><span>{s.outlook ? date(s.outlook.made) : t('ol.none')}</span></li>
        <li><span>{t('ol.sent.additions')}</span><span>{s.sent.additions ?? t('ol.none')}</span></li>
      </ul>
    </div>
  </div>
  <p><strong>{t('ol.sent.never')}</strong> {t('ol.sent.neverList')}</p>
  <p class="muted small">{t('ol.sent.later')}</p>
  {@render children?.()}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    font-size: 18px;
  }
  h3 {
    font-size: 15px;
  }
  p {
    margin: 0;
    max-width: 80ch;
  }
  .two {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 20px 40px;
  }
  .two p {
    margin: 4px 0 10px;
    color: var(--ink-2);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 14px;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    border-top: 1px solid var(--line-soft);
  }
  li span + span {
    text-align: right;
    color: var(--ink-2);
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 13px;
  }
</style>
