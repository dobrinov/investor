<script lang="ts">
  // A symbol such as VUAA that opens quick details: what the books know about
  // it (name, ISIN, what you hold and its last price with where it came
  // from), links to read more, and a question for your CFO.
  import { available } from '../lib/assistant.svelte'
  import { cfo } from '../lib/cfo.svelte'
  import { date, money, units as formatUnits } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { openLink } from '../lib/investments'
  import { app } from '../lib/state.svelte'

  let { symbol, name = null, isin = null }: { symbol: string; name?: string | null; isin?: string | null } = $props()

  let open = $state(false)
  let root = $state<HTMLSpanElement>()
  // Placed over the page, so a scrolling table does not cut it off.
  let place = $state({ top: 0, left: 0 })

  function toggle(e: MouseEvent): void {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    place = { top: r.bottom + 6, left: Math.max(8, Math.min(r.left, window.innerWidth - 348)) }
    open = !open
  }

  const s = $derived(app.snapshot)
  const instrument = $derived(s?.instruments.find((i) => i.symbol === symbol))
  const held = $derived((s?.valuations ?? []).filter((v) => v.symbol === symbol))
  const quote = $derived(held.find((v) => v.quote)?.quote ?? null)
  const fullName = $derived(name || instrument?.name || '')
  const code = $derived(isin || instrument?.isin || '')
  const base = $derived(s?.settings.base_currency ?? 'EUR')
  const cfoReady = available && !!cfo.settings

  const justEtf = $derived(code ? `https://www.justetf.com/en/etf-profile.html?isin=${encodeURIComponent(code)}` : `https://www.justetf.com/en/search.html?search=ETFS&query=${encodeURIComponent(symbol)}`)
  const search = $derived(`https://www.google.com/search?q=${encodeURIComponent([symbol, code, fullName].filter(Boolean).join(' '))}`)

  function site(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, '')
    } catch {
      return url
    }
  }

  function ask(): void {
    open = false
    app.view = 'cfo'
    window.scrollTo(0, 0)
    void cfo.ask(t('symbol.askText', { symbol: [symbol, fullName].filter(Boolean).join(' · ') }))
  }

  $effect(() => {
    if (!open) return
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent ? e.key === 'Escape' : !root?.contains(e.target as Node)) open = false
    }
    const away = () => (open = false)
    document.addEventListener('pointerdown', close)
    document.addEventListener('keydown', close)
    window.addEventListener('scroll', away, true)
    window.addEventListener('resize', away)
    return () => {
      document.removeEventListener('pointerdown', close)
      document.removeEventListener('keydown', close)
      window.removeEventListener('scroll', away, true)
      window.removeEventListener('resize', away)
    }
  })
</script>

<span class="symbol" bind:this={root}>
  <button type="button" class="name" aria-expanded={open} aria-haspopup="dialog" onclick={toggle}>{symbol}</button>
  {#if open}
    <div class="pop card" role="dialog" aria-label={symbol} style:top="{place.top}px" style:left="{place.left}px">
      <p class="title"><strong>{symbol}</strong>{#if fullName}<span class="muted">{` · ${fullName}`}</span>{/if}</p>
      {#if code}<p class="muted small num">ISIN {code}</p>{/if}
      {#if held.length}
        <ul>
          {#each held as h (h.broker)}
            <li>
              {t('symbol.held', { units: formatUnits(h.units), broker: h.broker })}
              {#if h.value !== undefined}· {money(h.value, base)}{/if}
              {#if h.gain !== undefined}<span class:up={Number(h.gain) >= 0} class:bad={Number(h.gain) < 0}> ({Number(h.gain) >= 0 ? '+' : ''}{money(h.gain, base)})</span>{/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted small">{t('symbol.notHeld')}</p>
      {/if}
      {#if quote}
        <p class="small">
          {t('symbol.price', { price: money(quote.price.amount, quote.price.currency), date: date(quote.date) })}
          {#if quote.url}<button type="button" class="link" onclick={() => openLink(quote.url!)}>{t('symbol.source', { site: site(quote.url) })}</button>{/if}
        </p>
      {/if}
      <div class="links">
        <button type="button" class="link" onclick={() => openLink(justEtf)}>{t('symbol.justEtf')} ↗</button>
        <button type="button" class="link" onclick={() => openLink(search)}>{t('symbol.search')} ↗</button>
        {#if cfoReady}<button type="button" class="link" onclick={ask}>{t('symbol.ask')}</button>{/if}
      </div>
    </div>
  {/if}
</span>

<style>
  .symbol {
    position: relative;
    display: inline-block;
  }
  .name {
    border: 0;
    padding: 0;
    background: none;
    font: inherit;
    font-weight: inherit;
    color: var(--accent);
    cursor: pointer;
    text-decoration: underline dotted;
    text-underline-offset: 3px;
  }
  .pop {
    position: fixed;
    z-index: 30;
    width: max-content;
    font-family: var(--sans);
    font-size: 14px;
    line-height: 1.45;
    color: var(--text, inherit);
    max-width: min(340px, 80vw);
    padding: 12px 14px;
    text-align: left;
    font-weight: 400;
    white-space: normal;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.12);
  }
  .pop p,
  .pop ul {
    margin: 0 0 6px;
  }
  .pop ul {
    padding-left: 18px;
  }
  .title {
    font-size: 15px;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin-top: 8px;
  }
  .link {
    border: 0;
    padding: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .up {
    color: var(--good, #1a7f37);
  }
  .bad {
    color: var(--bad, #b42318);
  }
</style>
