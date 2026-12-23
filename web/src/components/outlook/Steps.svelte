<script lang="ts">
  // How a chance was reached: the start, each adjustment and little data,
  // which add up to the chance.
  import { t } from '../../lib/i18n.svelte'
  import { pct, points, type View } from '../../lib/outlook.svelte'
  import ExternalLink from '../ExternalLink.svelte'
  import type { Finding } from '../../lib/outlook.svelte'

  let { view, findings, title = '' }: { view: View; findings: Finding[]; title?: string } = $props()
  const pages = (ids: string[] = []) => findings.filter((f) => ids.includes(f.id))
</script>

<div class="steps">
  {#if title}<h4>{title}</h4>{/if}
  <ol>
    <li>
      <span>{view.from_record ? view.start_why || t('ol.fromRecord') : t('ol.noRecord')}{#if view.from_record && Number(view.years) > 0}{' '}<span class="muted">· {t('ol.record', { n: Number(view.years) })}</span>{/if}</span>
      <span class="num">{pct(view.start, 2)}</span>
    </li>
    {#each view.steps as s, i (i)}
      <li><span>{s.why} {#each pages(s.findings) as f (f.id)}<ExternalLink href={f.url} />{' '}{/each}</span><span class="num">{points(s.points)}</span></li>
    {/each}
    {#if view.little_data}<li><span>{t('ol.littleData')}</span><span class="num">{points(view.little_data)}</span></li>{/if}
    <li class="sum"><span>{t('ol.chance')}</span><span class="num">{pct(view.chance, 2)}</span></li>
  </ol>
</div>

<style>
  h4 {
    margin: 0 0 4px;
    font-size: 14px;
  }
  ol {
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
    border-top: 1px solid var(--line);
  }
  .sum {
    font-weight: 600;
  }
</style>
