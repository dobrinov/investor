<script lang="ts">
  // A source's page, shown by its site's name; the app opens it in the browser.
  let { href }: { href: string } = $props()
  const host = $derived.by(() => {
    try {
      return new URL(href).host.replace(/^www\./, '')
    } catch {
      return ''
    }
  })
</script>

{#if host}<a class="md-link" {href} target="_blank" rel="noopener noreferrer">{host}</a>{:else}<span class="muted">—</span>{/if}
