<script lang="ts">
  // What a change the assistant asks for will write, as the person reads it
  // before approving: one line per field, and a list for several figures
  // (e.g. prices looked up on the web, each with the site it came from).
  let { args }: { args: Record<string, unknown> } = $props()

  const shown = $derived(Object.entries(args).filter(([, v]) => v !== null && v !== '' && v !== undefined && !(Array.isArray(v) && !v.length)))

  function site(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, '')
    } catch {
      return url
    }
  }

  /** One figure of a list: its values in order, the page last. */
  function line(item: unknown): { text: string; source?: string } {
    if (!item || typeof item !== 'object') return { text: String(item) }
    const { source, ...rest } = item as Record<string, unknown>
    const text = Object.values(rest).filter((v) => v !== null && v !== '' && v !== undefined).map(String).join(' · ')
    return typeof source === 'string' ? { text, source } : { text }
  }
</script>

<dl>
  {#each shown as [k, v] (k)}
    <div>
      <dt>{k.replaceAll('_', ' ')}</dt>
      {#if Array.isArray(v)}
        <dd>
          <ul class="figures">
            {#each v.map(line) as item, i (i)}
              <li>{item.text}{#if item.source}<span class="source" title={item.source}> · {site(item.source)}</span>{/if}</li>
            {/each}
          </ul>
        </dd>
      {:else}
        <dd>{typeof v === 'object' ? JSON.stringify(v) : String(v)}</dd>
      {/if}
    </div>
  {/each}
</dl>

<style>
  .figures {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .source {
    color: var(--muted, #666);
  }
</style>
