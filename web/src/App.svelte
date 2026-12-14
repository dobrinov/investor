<script lang="ts">
  import { i18n } from './lib/i18n.svelte'
  import { app } from './lib/state.svelte'
  import UpdateNotice from './components/UpdateNotice.svelte'
  import { bridge } from './lib/bridge.svelte'
  import OpenScreen from './screens/OpenScreen.svelte'
  import Shell from './screens/Shell.svelte'
  import { openLink } from './lib/investments'

  // A refresh reopens the file without the password when this tab kept the key.
  let resuming = $state(true)
  // `#example` (the marketing page links to it) opens the example portfolio;
  // `#example/trade` and the like come back to a screen after a refresh.
  void app
    .resume()
    .then(async (resumed) => {
      const [first, view] = location.hash.slice(1).split('/')
      if (!resumed && first === 'example') await app.openExample(i18n.lang, view)
    })
    .finally(() => (resuming = false))

  // The desktop app starts the connection for AI tools again if it was on.
  bridge.resume()

  $effect(() => {
    document.documentElement.lang = i18n.lang
  })

  // Links in answers open in the browser, also in the desktop app, where
  // the page itself must stay put.
  function follow(e: MouseEvent): void {
    const a = (e.target as Element | null)?.closest?.('a.md-link') as HTMLAnchorElement | null
    if (!a || !/^https?:\/\//.test(a.href)) return
    e.preventDefault()
    openLink(a.href)
  }
</script>

<svelte:document onclick={follow} />

{#if resuming}
  <!-- Nothing to show while the browser copy is reopened. -->
{:else if app.book && app.snapshot}
  <Shell />
{:else}
  <OpenScreen />
{/if}
<UpdateNotice />
