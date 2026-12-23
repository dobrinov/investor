<script lang="ts">
  // The prediction log: off by default, plain text beside the file. Turning
  // it off keeps the file; deleting it is separate and asks first.
  import { desktop } from '../../lib/files'
  import { t } from '../../lib/i18n.svelte'
  import { deleteLog, logName, type LogSettings } from '../../lib/outlook.svelte'
  import { app } from '../../lib/state.svelte'

  const log = $derived.by(() => {
    void app.snapshot
    return app.book ? app.book.outlookCall('log_settings_now', {}, '', new Date().toISOString().slice(0, 10)) as LogSettings : null
  })
  let asking = $state(false)
  let note = $state('')
  async function set(change: Partial<LogSettings>): Promise<void> {
    note = ''
    await app.outlookWrite('log_settings', { settings: { ...log!, ...change } })
  }
  async function remove(): Promise<void> {
    asking = false
    try {
      await deleteLog()
      await set({ on: false })
      note = t('ol.log.deleted')
    } catch (e) {
      note = e instanceof Error ? e.message : String(e)
    }
  }
</script>

{#if log}
  <section class="card" aria-labelledby="log-title">
    <h2 id="log-title">{t('ol.log.title')}</h2>
    <p class="muted">{t('ol.log.what')}</p>
    {#if !desktop}<p>{t('ol.log.desktop')}</p>
    {:else}
      <label><input type="checkbox" checked={log.on} onchange={(e) => set({ on: e.currentTarget.checked })} /><span><strong>{t('ol.log.keep')}</strong><br /><span class="muted">{t('ol.log.where', { name: logName(), file: app.fileName })}</span></span></label>
      <div class="notice"><strong>{t('ol.log.open1')}</strong> {t('ol.log.open2')}</div>
      <label><input type="checkbox" checked={log.simulations} disabled={!log.on} onchange={(e) => set({ simulations: e.currentTarget.checked })} /><span>{t('ol.log.simulations')}</span></label>
      <label><input type="checkbox" checked={log.talks} disabled={!log.on} onchange={(e) => set({ talks: e.currentTarget.checked })} /><span>{t('ol.log.talks')}</span></label>
      <label><input type="checkbox" checked={log.amounts} disabled={!log.on} onchange={(e) => set({ amounts: e.currentTarget.checked })} /><span>{t('ol.log.amounts')}</span></label>
      {#if asking}
        <div class="sure" role="alertdialog" aria-labelledby="log-sure"><strong id="log-sure">{t('ol.log.sure', { name: logName() })}</strong><p>{t('ol.log.lost')}</p><div class="row"><button class="btn" onclick={remove}>{t('ol.log.delete')}</button><button class="btn ghost" onclick={() => (asking = false)}>{t('common.cancel')}</button></div></div>
      {:else if app.path}<div><button class="btn ghost" onclick={() => (asking = true)}>{t('ol.log.delete')}…</button></div>{/if}
      {#if note}<p role="status">{note}</p>{/if}
    {/if}
  </section>
{/if}

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 {
    font-size: 16px;
  }
  p {
    margin: 0;
    max-width: 70ch;
  }
  label {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    min-height: 44px;
    max-width: 70ch;
  }
  input {
    width: 20px;
    height: 20px;
    margin: 2px 0 0;
    flex: none;
    accent-color: var(--accent);
  }
  .sure {
    padding: 14px 16px;
    border-radius: 8px;
    border: 1px solid var(--field);
    background: var(--surface-2);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
</style>
