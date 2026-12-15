<script lang="ts">
  import { describe } from '../lib/describe'
  import { date, money, units } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import { app } from '../lib/state.svelte'
  import { available } from '../lib/assistant.svelte'
  import { cfo } from '../lib/cfo.svelte'

  const s = $derived(app.snapshot!)
  const within = (name: string, prefix: string) => name === prefix || name.startsWith(`${prefix}:`)
  let tab = $state<'journal' | 'trial'>('journal')
  let query = $state('')
  let only = $state('')
  let from = $state('')
  let to = $state('')

  // Each description in the chosen language, worked out once per change.
  const described = $derived(new Map(s.entries.map((e) => [e.id, describe(e.description)])))
  const entries = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return s.entries.filter(
      (e) =>
        (!q ||
          e.description.toLowerCase().includes(q) ||
          described.get(e.id)!.toLowerCase().includes(q) ||
          e.id.toLowerCase().includes(q) ||
          (e.notes ?? []).some((n) => n.toLowerCase().includes(q)) ||
          e.postings.some((p) => p.account.toLowerCase().includes(q))) &&
        (!only || e.postings.some((p) => within(p.account, only))) &&
        (!from || e.date >= from) &&
        (!to || e.date <= to),
    )
  })
  const filtered = $derived(!!(query.trim() || only || from || to))
  const accounts = $derived(s.trial_balance.map((r) => r.account))

  // The entry shown in the side panel: the one picked, else the newest shown.
  let picked = $state<string | null>(null)
  const selected = $derived(entries.find((e) => e.id === picked) ?? entries[0])
  let panel = $state<HTMLElement>()
  function pick(id: string): void {
    picked = id
    if (matchMedia('(max-width: 1100px)').matches) void Promise.resolve().then(() => panel?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
  }

  /** An account without its kind, read as words: Cash · OBB-GBP · GBP. */
  const short = (name: string) => name.split(':').slice(name.includes(':') ? 1 : 0).join(' · ')
  /** How much an entry moved, in the base currency: its debits. */
  const size = (e: { postings: { base: string }[] }) => e.postings.reduce((sum, p) => sum + Math.max(0, Number(p.base)), 0)
  // One account's history: every posting to it (or to the accounts under it),
  // oldest first for the running balance, shown newest first.
  let account = $state<string | null>(null)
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

<header class="page-head">
  <div class="title">
    <h1>{t('nav.ledger')}</h1>
    <p class="muted">{t('ledger.subtitle')}</p>
  </div>
  {#if !account}
    <div class="tabs" role="tablist" aria-label={t('ledger.views')}>
      <button role="tab" aria-selected={tab === 'journal'} class:on={tab === 'journal'} onclick={() => (tab = 'journal')}>{t('ledger.journal')}</button>
      <button role="tab" aria-selected={tab === 'trial'} class:on={tab === 'trial'} onclick={() => (tab = 'trial')}>{t('ledger.trialBalance')}</button>
    </div>
  {/if}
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
{:else if tab === 'journal'}
  <form class="card filters" role="search" onsubmit={(e) => e.preventDefault()}>
    <label class="field grow">{t('ledger.search')}<input type="search" placeholder={t('ledger.filterPlaceholder')} bind:value={query} /></label>
    <label class="field">{t('ledger.account')}
      <select bind:value={only}>
        <option value="">{t('ledger.allAccounts')}</option>
        {#each accounts as a (a)}<option value={a}>{a}</option>{/each}
      </select>
    </label>
    <label class="field">{t('ledger.from')}<input type="date" bind:value={from} max={to || undefined} /></label>
    <label class="field">{t('ledger.to')}<input type="date" bind:value={to} min={from || undefined} /></label>
    {#if filtered}<button type="button" class="btn ghost" onclick={() => ((query = ''), (only = ''), (from = ''), (to = ''))}>{t('ledger.clear')}</button>{/if}
  </form>

  <div class="journal">
    <section class="card entries" aria-label={t('ledger.journal')}>
      <div class="table-wrap">
        <table>
          <thead>
            <tr><th scope="col">{t('ledger.date')}</th><th scope="col">{t('ledger.entry')}</th><th scope="col" class="accts-col">{t('ledger.accounts')}</th><th scope="col" class="right">{t('ledger.size', { currency: s.settings.base_currency })}</th></tr>
          </thead>
          <tbody>
            {#each entries as e (e.id)}
              <tr class:on={selected?.id === e.id}>
                <td class="num nowrap muted">{date(e.date)}</td>
                <th scope="row" class="what">
                  <button class="pick" aria-pressed={selected?.id === e.id} onclick={() => pick(e.id)}>{described.get(e.id) ?? e.description}</button>
                  <span class="meta"><span class="num">{e.id}</span>{#if e.source} · <span class="chip">{source(e)}</span>{/if}{#if e.venue} · <span class="chip" class:warn={e.venue.assumed}>{t('ledger.venue', { code: e.venue.code })}</span>{/if}</span>
                </th>
                <td class="accts-col">
                  <span class="accts">{#each e.postings as p, k (k)}<span>{short(p.account)}</span>{/each}</span>
                </td>
                <td class="right num">{money(size(e))}</td>
              </tr>
            {:else}
              <tr><td colspan="4" class="muted">{filtered ? t('ledger.noMatch') : t('ledger.empty')}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    {#if selected}
      {@const e = selected}
      <aside class="card detail" aria-labelledby="entry-title" bind:this={panel}>
        <div>
          <span class="muted num small">{e.id} · {date(e.date)}</span>
          <h2 id="entry-title">{described.get(e.id) ?? e.description}</h2>
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr><th scope="col">{t('ledger.account')}</th><th scope="col" class="right">{t('ledger.debit')}</th><th scope="col" class="right">{t('ledger.credit')}</th></tr>
            </thead>
            <tbody>
              {#each e.postings as p, i (i)}
                {@const value = Number(p.base)}
                <tr>
                  <td class:credit={value < 0}>
                    <button class="account num" onclick={() => open(p.account)}>{p.account}</button>
                    {#if p.amount.currency !== s.settings.base_currency}<span class="muted sub">{money(p.amount.amount, p.amount.currency)}</span>{/if}
                    {#if p.units}<span class="muted sub">{t('ledger.units', { units: units(Math.abs(Number(p.units))) })}</span>{/if}
                  </td>
                  <td class="right num">{value > 0 ? money(value) : ''}</td>
                  <td class="right num">{value < 0 ? money(-value) : ''}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#each e.notes ?? [] as note, i (i)}<p class="note">{describe(note)}</p>{/each}
        {#if e.source || e.venue}
          <p class="small muted">
            {#if e.source}{source(e)}{/if}{#if e.source && e.venue} · {/if}{#if e.venue}{t('ledger.venue', { code: e.venue.code })}{/if}
          </p>
        {/if}
        {#if cfoReady}<button class="btn" onclick={() => askCfo(t('ledger.askEntry', { id: e.id }))}>{t('ledger.askAboutEntry')}</button>{/if}
      </aside>
    {/if}
  </div>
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
  header p {
    margin: 0;
  }
  .account,
  .crumb,
  .pick {
    border: 0;
    padding: 0;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .account:hover,
  .crumb,
  .pick:hover {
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
  .small {
    font-size: 13px;
  }
  .tabs {
    display: flex;
    gap: 4px;
    padding: 3px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .tabs button {
    min-height: 38px;
    padding: 0 14px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink-2);
    font: 500 14px var(--sans);
    cursor: pointer;
  }
  .tabs button.on {
    background: var(--accent-tint);
    color: var(--accent-strong);
    font-weight: 600;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 12px;
    padding: 16px 20px;
  }
  .filters .field {
    flex: 1 1 160px;
  }
  .filters .grow {
    flex: 3 1 260px;
  }
  .journal {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 380px;
    gap: 20px;
    align-items: start;
  }
  .entries {
    padding: 4px 8px;
  }
  tr.on td,
  tr.on th {
    background: var(--accent-soft);
  }
  th.what {
    font: 400 14px var(--sans);
    color: var(--ink);
    text-transform: none;
    letter-spacing: 0;
    border-bottom-color: var(--line-soft);
  }
  .pick {
    font-weight: 600;
  }
  .meta {
    display: block;
    margin-top: 2px;
    font-size: 12px;
    color: var(--muted);
  }
  .chip {
    display: inline-block;
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--line-soft);
    color: var(--ink-2);
  }
  .chip.warn {
    background: var(--warn-tint);
    color: var(--warn-ink);
  }
  .accts {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .detail {
    position: sticky;
    top: 72px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .detail h2 {
    margin-top: 4px;
    font-size: 18px;
  }
  .detail p {
    margin: 0;
  }
  .detail .btn {
    align-self: flex-start;
  }
  .sub {
    display: block;
    font-size: 12px;
  }
  td.credit {
    padding-left: 28px;
  }
  .note {
    padding: 10px 12px;
    border-radius: 8px;
    font-size: 13px;
    line-height: 1.45;
    color: var(--warn-ink);
    background: var(--warn-soft);
    border: 1px solid var(--warn-line);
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
  @media (max-width: 1100px) {
    .journal {
      grid-template-columns: minmax(0, 1fr);
    }
    .detail {
      position: static;
    }
  }
  @media (max-width: 720px) {
    .accts-col {
      display: none;
    }
  }
</style>
