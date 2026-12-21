<script lang="ts">
  // Update prices with Claude: Claude Code reads the latest prices of the
  // holdings and the exchange rates from public pages. It is sent only
  // symbols, ISINs and currencies, never units or amounts. What it finds is
  // shown with each page; nothing changes until the person accepts.
  import { canRead, lookUpPrices, type FoundPrice, type FoundRate, type PriceAsk } from '../lib/claude'
  import { date, rate as formatRate } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { currenciesNeeded } from '../lib/noticed'
  import { app } from '../lib/state.svelte'
  import ExternalLink from './ExternalLink.svelte'

  let { old = 0 }: { old?: number } = $props()

  const s = $derived(app.snapshot!)
  const base = $derived(s.settings.base_currency)
  const names = $derived(new Map(s.instruments.map((i) => [i.symbol, i])))
  const asks = $derived.by((): PriceAsk[] => {
    const seen = new Map<string, PriceAsk>()
    for (const v of s.valuations) {
      if (v.broker === 'PHYSICAL' || Number(v.units) <= 0 || seen.has(v.symbol)) continue
      const i = names.get(v.symbol)
      const ask: PriceAsk = { symbol: v.symbol, currency: v.quote?.price.currency ?? i?.currency ?? base }
      if (i?.name) ask.name = i.name
      if (i?.isin) ask.isin = i.isin
      seen.set(v.symbol, ask)
    }
    return [...seen.values()]
  })
  const currencies = $derived(currenciesNeeded(s))
  const lastPrice = (symbol: string) => s.valuations.find((v) => v.symbol === symbol)?.quote
  const lastRate = (currency: string) => new Map(s.fx).get(currency)

  let busy = $state(false)
  let error = $state('')
  let found = $state<{ prices: FoundPrice[]; rates: FoundRate[] } | null>(null)
  let saved = $state(false)

  async function look(): Promise<void> {
    busy = true
    error = ''
    saved = false
    try {
      found = await lookUpPrices(asks, currencies, base)
      if (!found.prices.length && !found.rates.length) error = t('prices.noneFound')
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  async function accept(): Promise<void> {
    if (!found) return
    try {
      await app.assistantCall('update_prices', found)
      found = null
      saved = true
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    }
  }

  const missing = $derived(found ? asks.filter((a) => !found!.prices.some((p) => p.symbol === a.symbol)).map((a) => a.symbol) : [])
  const moved = (now: string, before?: string) => (before ? Math.abs(Number(now) / Number(before) - 1) > 0.2 : false)
</script>

{#if canRead() && asks.length}
  <div class="claude-prices">
    {#if !found}
      <button class="btn" class:ghost={!old} onclick={look} disabled={busy}>{busy ? t('prices.looking') : t('prices.update')}</button>
      {#if saved}<span class="muted small" role="status">{t('prices.saved')}</span>{/if}
      {#if error}<span class="error small" role="alert">{error}</span>{/if}
    {/if}
  </div>
  {#if found && (found.prices.length || found.rates.length)}
    <section class="card review" aria-labelledby="prices-review">
      <div class="head">
        <h2 id="prices-review">{t('prices.reviewTitle')}</h2>
        <span class="muted small">{t('prices.reviewNote')}</span>
      </div>
      <div class="scroll">
        <table>
          <thead><tr><th>{t('prices.what')}</th><th class="r">{t('prices.before')}</th><th class="r">{t('prices.now')}</th><th>{t('common.date')}</th><th>{t('prices.source')}</th></tr></thead>
          <tbody>
            {#each found.prices as p (p.symbol)}
              {@const before = lastPrice(p.symbol)}
              <tr class:warn={moved(p.price, before?.price.amount)}>
                <td><strong>{p.symbol}</strong></td>
                <td class="r num">{before ? `${before.price.amount} ${before.price.currency}` : '—'}</td>
                <td class="r num">{p.price} {p.currency}</td>
                <td class="num">{date(p.date)}</td>
                <td><ExternalLink href={p.source} /></td>
              </tr>
            {/each}
            {#each found.rates as r (r.currency)}
              {@const before = lastRate(r.currency)}
              <tr>
                <td><strong>{r.currency}</strong> <span class="muted small">{t('prices.perBase', { base })}</span></td>
                <td class="r num">{before ? formatRate(1 / Number(before.rate)) : '—'}</td>
                <td class="r num">{formatRate(Number(r.per_base))}</td>
                <td class="num">{date(r.date)}</td>
                <td><ExternalLink href={r.source} /></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if found.prices.some((p) => moved(p.price, lastPrice(p.symbol)?.price.amount))}<p class="small warn-text">{t('prices.bigMove')}</p>{/if}
      {#if missing.length}<p class="muted small">{t('prices.missing', { symbols: missing.join(', ') })}</p>{/if}
      <div class="actions">
        <button class="btn" onclick={accept}>{t('prices.accept')}</button>
        <button class="btn ghost" onclick={() => (found = null)}>{t('prices.discard')}</button>
      </div>
      <p class="muted small">{t('prices.private')}</p>
    </section>
  {/if}
{/if}

<style>
  .claude-prices {
    margin: -8px 0 18px;
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .review {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-bottom: 20px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 6px;
  }
  .head h2 {
    margin: 0;
    font-size: 1.05rem;
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.92rem;
  }
  th,
  td {
    text-align: left;
    padding: 8px 10px;
    border-top: 1px solid var(--line-soft);
    white-space: nowrap;
  }
  th {
    font-weight: 500;
    color: var(--muted);
    font-size: 0.82rem;
    border-top: none;
  }
  .r {
    text-align: right;
  }
  tr.warn td {
    background: var(--warn-soft);
  }
  .warn-text {
    color: var(--warn-ink);
  }
  .actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .small {
    font-size: 0.85rem;
  }
  .error {
    color: var(--warn-ink);
  }
</style>
