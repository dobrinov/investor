<script lang="ts">
  import { describe } from '../lib/describe'
  import { date, money, units } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { app } from '../lib/state.svelte'
  import { available } from '../lib/assistant.svelte'
  import { cfo } from '../lib/cfo.svelte'

  const s = $derived(app.snapshot!)
  let tab = $state<'journal' | 'trial'>('journal')
  let query = $state('')

  // Each description in the chosen language, worked out once per change.
  const described = $derived(new Map(s.entries.map((e) => [e.id, describe(e.description)])))
  const entries = $derived.by(() => {
    const q = query.trim().toLowerCase()
    if (!q) return s.entries
    return s.entries.filter(
      (e) =>
        e.description.toLowerCase().includes(q) ||
        described.get(e.id)!.toLowerCase().includes(q) ||
        e.id.toLowerCase().includes(q) ||
        e.postings.some((p) => p.account.toLowerCase().includes(q)),
    )
  })
  // One account's history: every posting to it (or to the accounts under it),
  // oldest first for the running balance, shown newest first.
  let account = $state<string | null>(null)
  const within = (name: string, prefix: string) => name === prefix || name.startsWith(`${prefix}:`)
  const history = $derived.by(() => {
    if (!account) return []
    const acc = account
    const rows = [...s.entries]
      .sort((a, b) => a.date.localeCompare(b.date) || a.id.localeCompare(b.id))
      .flatMap((e) => e.postings.filter((p) => within(p.account, acc)).map((p) => ({ e, p })))
    let balance = 0
    const held = new Map<string, number>()
    const out = rows.map(({ e, p }) => {
      balance += Number(p.base)
      held.set(p.amount.currency, (held.get(p.amount.currency) ?? 0) + Number(p.amount.amount))
      return { e, p, balance, held: new Map(held) }
    })
    return out.reverse()
  })
  const heldNow = $derived(history[0] ? [...history[0].held].filter(([, a]) => Math.abs(a) > 1e-9) : [])

  // The CFO can explain an entry or an account and correct how it is filed.
  const cfoReady = available && !!cfo.settings
  function askCfo(question: string): void {
    app.view = 'cfo'
    window.scrollTo(0, 0)
    void cfo.ask(question)
  }
  function source(e: { source?: { file: string; line: number } | null }): string {
    if (!e.source) return ''
    if (e.source.file === 'manual') return t('ledger.manual')
    return e.source.line ? t('ledger.source', { file: e.source.file, line: e.source.line }) : e.source.file
  }

  function open(name: string): void {
    account = name
    window.scrollTo(0, 0)
  }

  const totals = $derived(
    s.trial_balance.reduce((sum, r) => ({ debit: sum.debit + Number(r.debit), credit: sum.credit + Number(r.credit) }), { debit: 0, credit: 0 }),
  )
</script>

<header>
  <h1>{t('nav.ledger')}</h1>
  <p class="muted">{t('ledger.subtitle')}</p>
</header>

{#if account}
  {@const parts = account.split(':')}
  <section class="card history" aria-labelledby="history-title">
    <div class="history-head">
      <button class="btn ghost" onclick={() => (account = null)}>← {t('ledger.back')}</button>
      <h2 id="history-title" class="num" aria-label={account}>
        {#each parts as part, i (i)}
          {#if i}<span class="muted">:</span>{/if}{#if i < parts.length - 1}<button class="crumb" onclick={() => open(parts.slice(0, i + 1).join(':'))}>{part}</button>{:else}{part}{/if}
        {/each}
      </h2>
      {#if cfoReady}<button class="btn ghost" onclick={() => askCfo(t('ledger.askAccount', { account: account! }))}>{t('ledger.askCfo')}</button>{/if}
    </div>
    <p class="muted">
      {t('ledger.historyCount', { count: history.length })}
      {#if heldNow.length}· {t('ledger.balanceNow')}: {heldNow.map(([c, a]) => money(a, c)).join(' · ')}{/if}
    </p>
    <div class="table-wrap">
      <table>
        <thead>
          <tr><th>{t('ledger.date')}</th><th>{t('ledger.entry')}</th><th class="right">{t('ledger.amount')}</th><th class="right">{t('ledger.debit')}</th><th class="right">{t('ledger.credit')}</th><th class="right">{t('ledger.balance')}</th></tr>
        </thead>
        <tbody>
          {#each history as row, i (i)}
            {@const value = Number(row.p.base)}
            <tr>
              <td class="num nowrap">{date(row.e.date)}</td>
              <td>
                <span class="muted num">{row.e.id}</span> · {described.get(row.e.id) ?? row.e.description}
                {#if row.p.account !== account}<span class="muted num"> · {row.p.account.slice(account.length + 1)}</span>{/if}
                {#each row.e.notes ?? [] as note, j (j)}<span class="muted"> · {describe(note)}</span>{/each}
              </td>
              <td class="right num muted">{row.p.amount.currency !== s.settings.base_currency || row.p.units ? (row.p.units ? units(Number(row.p.units)) : money(row.p.amount.amount, row.p.amount.currency)) : ''}</td>
              <td class="right num">{value > 0 ? money(value) : ''}</td>
              <td class="right num">{value < 0 ? money(-value) : ''}</td>
              <td class="right num">{money(row.balance)}</td>
            </tr>
          {:else}
            <tr><td colspan="6" class="muted">{t('ledger.empty')}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
{:else}
<div class="tabs" role="tablist" aria-label={t('ledger.views')}>
  <button role="tab" aria-selected={tab === 'journal'} class:on={tab === 'journal'} onclick={() => (tab = 'journal')}>{t('ledger.journal')}</button>
  <button role="tab" aria-selected={tab === 'trial'} class:on={tab === 'trial'} onclick={() => (tab = 'trial')}>{t('ledger.trialBalance')}</button>
</div>

{#if tab === 'journal'}
  <label class="filter">
    <span class="sr-only">{t('ledger.filter')}</span>
    <input class="input" type="search" placeholder={t('ledger.filterPlaceholder')} bind:value={query} />
  </label>
  {#each entries as e (e.id)}
    <article class="card entry">
      <div class="entry-head">
        <span><span class="muted num">{e.id} · {date(e.date)}</span> · <strong>{described.get(e.id) ?? e.description}</strong></span>
        <span class="tags">
          {#if e.venue}<span class="pill" class:warn={e.venue.assumed}>{t('ledger.venue', { code: e.venue.code })}</span>{/if}
          {#if e.source}<span class="pill plain">{source(e)}</span>{/if}
          {#if cfoReady}<button class="ask" onclick={() => askCfo(t('ledger.askEntry', { id: e.id }))}>{t('ledger.askCfo')}</button>{/if}
        </span>
      </div>
      <div class="table-wrap">
        <table>
          <thead>
            <tr><th>{t('ledger.account')}</th><th class="right">{t('ledger.amount')}</th><th class="right">{t('ledger.debit')}</th><th class="right">{t('ledger.credit')}</th></tr>
          </thead>
          <tbody>
            {#each e.postings as p, i (i)}
              {@const value = Number(p.base)}
              <tr>
                <td class:credit={value < 0}>
                  <button class="account num" onclick={() => open(p.account)}>{p.account}</button>
                  {#if p.units}<span class="muted"> · {t('ledger.units', { units: units(Math.abs(Number(p.units))) })}</span>{/if}
                </td>
                <td class="right num muted">{p.amount.currency !== s.settings.base_currency ? money(p.amount.amount, p.amount.currency) : ''}</td>
                <td class="right num">{value > 0 ? money(value) : ''}</td>
                <td class="right num">{value < 0 ? money(-value) : ''}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#each e.notes ?? [] as note, i (i)}
        <p class="note">{describe(note)}</p>
      {/each}
    </article>
  {:else}
    <p class="muted">{query ? t('ledger.noMatch') : t('ledger.empty')}</p>
  {/each}
{:else}
  <section class="card">
    <div class="table-wrap">
      <table>
        <thead>
          <tr><th>{t('ledger.account')}</th><th class="right">{t('ledger.debit')}</th><th class="right">{t('ledger.credit')}</th></tr>
        </thead>
        <tbody>
          {#each s.trial_balance as r (r.account)}
            <tr>
              <td><button class="account num" onclick={() => open(r.account)}>{r.account}</button></td>
              <td class="right num">{Number(r.debit) ? money(r.debit) : ''}</td>
              <td class="right num">{Number(r.credit) ? money(r.credit) : ''}</td>
            </tr>
          {/each}
          <tr class="total">
            <td>{t('ledger.total')}</td>
            <td class="right num">{money(totals.debit)}</td>
            <td class="right num">{money(totals.credit)}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <p class="balanced">{Math.abs(totals.debit - totals.credit) < 0.005 ? t('ledger.inBalance') : t('ledger.outOfBalance')}</p>
  </section>
{/if}
{/if}

<style>
  .account,
  .crumb {
    border: 0;
    padding: 0;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .account:hover,
  .crumb {
    color: var(--accent);
    text-decoration: underline;
  }
  .history {
    display: grid;
    gap: 12px;
  }
  .history p {
    margin: 0;
  }
  .history-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }
  .history-head h2 {
    margin: 0;
    font-size: 18px;
    overflow-wrap: anywhere;
  }
  .nowrap {
    white-space: nowrap;
  }
  header {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  h1 {
    font-size: 28px;
  }
  header p {
    margin: 0;
  }
  .tabs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid var(--line);
  }
  .tabs button {
    min-height: 44px;
    padding: 0 14px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--muted);
    font: 500 14px var(--sans);
    cursor: pointer;
  }
  .tabs button.on {
    color: var(--ink);
    border-bottom-color: var(--accent);
    font-weight: 600;
  }
  .filter {
    max-width: 360px;
  }
  .entry {
    padding: 0;
    overflow: hidden;
  }
  .entry-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 8px;
    padding: 12px 16px;
    background: var(--surface-2);
    border-bottom: 1px solid var(--line-soft);
    font-size: 14px;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .ask {
    border: 0;
    background: none;
    padding: 0 4px;
    color: var(--accent);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  .ask:hover {
    text-decoration: underline;
  }
  td.credit {
    padding-left: 32px;
  }
  .note {
    margin: 0;
    padding: 10px 16px;
    font-size: 13px;
    color: var(--warn-ink);
    background: var(--warn-soft);
    border-top: 1px solid var(--warn-line);
  }
  .total td {
    font-weight: 600;
    border-bottom: 0;
  }
  .balanced {
    margin: 12px 0 0;
    font-weight: 600;
    color: var(--accent);
  }
</style>
