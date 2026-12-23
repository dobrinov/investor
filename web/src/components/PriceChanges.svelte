<script lang="ts">
  // What moved your holdings: each price change over a period, worked out by
  // the core from the prices in the file, and on request why, from public
  // pages Claude reads. Claude is sent the securities and their changes,
  // never units or amounts.
  import { canRead, explainChanges, type ChangeAsk } from '../lib/claude'
  import { explanationOf, keepExplanations } from '../lib/explanations.svelte'
  import { date, money } from '../lib/format'
  import { i18n, t } from '../lib/i18n.svelte'
  import { byFamily, priceChanges, type Family, type PriceChange } from '../lib/positioning'
  import { app } from '../lib/state.svelte'
  import ExternalLink from './ExternalLink.svelte'

  let { family }: { family: (symbol: string) => Family } = $props()

  const PERIODS = [
    { days: 7, key: 'chg.week' },
    { days: 30, key: 'chg.month' },
    { days: 90, key: 'chg.quarter' },
    { days: 365, key: 'chg.year' },
  ] as const
  /** The most changes looked up at once, largest effect first. */
  const MOST = 10

  let days = $state(30)
  let busy = $state(false)
  let error = $state('')
  const c = $derived.by(() => {
    void app.snapshot
    return priceChanges(days)
  })
  const groups = $derived(
    byFamily(c?.holdings ?? [], (h) => family(h.symbol)).map((g) => ({
      ...g,
      // A subtotal only when every part of it is known.
      effect: g.items.every((h) => h.effect !== null) ? g.items.reduce((sum, h) => sum + h.effect!, 0) : null,
    })),
  )
  const asked = $derived((c?.holdings ?? []).filter((h) => h.price_pct !== 0).slice(0, MOST))
  const explained = $derived(asked.length > 0 && asked.every((h) => explanationOf(h)))
  const anyExplained = $derived((c?.holdings ?? []).some((h) => explanationOf(h)))

  const percent = (v: number) => new Intl.NumberFormat(i18n.lang, { style: 'percent', maximumFractionDigits: 1, signDisplay: 'exceptZero' }).format(v / 100)
  const signedMoney = (v: number, currency: string) => (v > 0 ? '+' : '') + money(v, currency)
  const tone = (v: number) => (v > 0 ? 'good' : v < 0 ? 'bad' : 'flat')

  async function explain(): Promise<void> {
    const changes: PriceChange[] = [...asked]
    const asks = changes.map((h): ChangeAsk => ({
      symbol: h.symbol,
      ...(h.name ? { name: h.name } : {}),
      ...(h.isin ? { isin: h.isin } : {}),
      currency: h.currency,
      from: h.from.date,
      to: h.to.date,
      change_pct: h.price_pct,
    }))
    busy = true
    error = ''
    try {
      keepExplanations(changes, await explainChanges(asks))
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }
</script>

{#if c && (c.holdings.length || c.unknown.length)}
  <section class="card changes" aria-labelledby="changes-title">
    <div class="head">
      <h2 id="changes-title">{t('chg.title')}</h2>
      <label class="period">
        {t('chg.period')}
        <select bind:value={days}>
          {#each PERIODS as p (p.days)}<option value={p.days}>{t(p.key)}</option>{/each}
        </select>
      </label>
    </div>
    <p class="muted small">{t('chg.hint')}</p>

    {#if c.holdings.length}
      <div class="scroll">
        <table>
          <thead><tr><th>{t('pos.holding')}</th><th class="r">{t('chg.price')}</th><th class="r">{t('chg.currency')}</th><th class="r">{t('chg.effect')}</th></tr></thead>
          {#each groups as g (g.family)}
          <tbody>
            <tr class="group">
              <th scope="row" colspan="3">{t(`map.family.${g.family}`)}</th>
              <td class="r num">{#if g.effect === null}—{:else}{signedMoney(g.effect, c.base_currency)}{/if}</td>
            </tr>
          </tbody>
          {#each g.items as h (h.symbol)}
            {@const e = explanationOf(h)}
            <tbody>
              <tr>
                <td><strong>{h.symbol}</strong> <span class="muted small">{h.name}</span><br /><span class="muted small">{t('chg.between', { from: date(h.from.date), to: date(h.to.date) })}</span></td>
                <td class="r num {tone(h.price_pct)}">{percent(h.price_pct)}</td>
                <td class="r num">{#if h.currency === c.base_currency}<span class="muted">—</span>{:else if h.currency_pct === null}<span class="muted small">{t('chg.noRate', { currency: h.currency })}</span>{:else}<span class={tone(h.currency_pct)}>{percent(h.currency_pct)}</span> <span class="muted small">{h.currency}</span>{/if}</td>
                <td class="r num">{#if h.effect === null}—{:else}<span class={tone(h.effect)}>{signedMoney(h.effect, c.base_currency)}</span>{#if !h.effect_has_currency}<br /><span class="muted small">{t('chg.priceOnly')}</span>{/if}{/if}</td>
              </tr>
              {#if e}
                <tr class="why">
                  <td colspan="4">
                    {#if e.certainty === 'unclear'}<span class="muted">{t('chg.unclear')}</span>{:else}
                      <span class="tag" class:warn={e.certainty === 'mismatch'}>{t(`chg.${e.certainty}`)}</span>
                      <ul>
                        {#each e.reasons as r, i (i)}<li>{r.why} <ExternalLink href={r.source} /></li>{/each}
                      </ul>
                    {/if}
                  </td>
                </tr>
              {/if}
            </tbody>
          {/each}
          {/each}
        </table>
      </div>
    {:else}
      <p class="muted">{t('chg.none')}</p>
    {/if}
    {#if c.unknown.length}<p class="muted small">{t('chg.unknown', { symbols: c.unknown.map((u) => u.symbol).join(', ') })}</p>{/if}

    {#if asked.length}
      {#if canRead()}
        <div class="actions">
          <button class="btn" class:ghost={explained} onclick={explain} disabled={busy}>{busy ? t('chg.asking') : explained ? t('chg.again') : t('chg.explain')}</button>
          {#if c.holdings.length > MOST}<span class="muted small">{t('chg.most', { count: MOST })}</span>{/if}
        </div>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        {#if anyExplained}<p class="muted small">{t('chg.caution')}</p>{/if}
        <p class="muted small">{t('chg.private')}</p>
      {:else}
        <p class="muted small">{t('chg.how')}</p>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .changes {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-bottom: 20px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  h2 {
    font-size: 16px;
    margin: 0;
  }
  p {
    margin: 0;
  }
  .small {
    font-size: 13px;
  }
  .period {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }
  .period select {
    font: inherit;
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid var(--field);
    background: var(--surface);
    color: var(--ink);
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    vertical-align: top;
    padding: 8px 6px;
  }
  .r {
    text-align: right;
  }
  td.r {
    white-space: nowrap;
  }
  .group th,
  .group td {
    background: var(--ground);
    color: var(--ink);
    font-weight: 600;
    font-size: 14px;
  }
  .why td {
    border-top: none;
    padding-top: 0;
    white-space: normal;
    font-size: 14px;
  }
  .why ul {
    margin: 4px 0 0;
    padding-left: 1.1em;
    max-width: 76ch;
  }
  .why li {
    margin: 4px 0;
  }
  .tag {
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
  }
  .tag.warn {
    color: var(--warn-ink);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .good {
    color: var(--gain);
  }
  .bad {
    color: var(--warn);
  }
  .flat {
    color: var(--muted);
  }
</style>
