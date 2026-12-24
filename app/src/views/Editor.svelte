<script lang="ts">
  import { onMount } from 'svelte';
  import { api, on, applyTheme, noteActivity, type Status } from '../lib/api';
  import Setup from '../editor/Setup.svelte';
  import Unlock from '../editor/Unlock.svelte';
  import Main from '../editor/Main.svelte';
  import { isMobile } from '../lib/api';
  import { bubble, startBubbleIfWanted } from '../lib/bubble';

  let { route = '' }: { route?: string } = $props();

  let status = $state<Status | null>(null);
  let nav = $state(route);

  async function refresh() {
    status = await api.status();
    const s = await api.getSettings();
    applyTheme(s.theme);
  }

  // On Android a tap on the bubble brings up the list of the entries put on the tab.
  function fromBubble() {
    bubble.fromBubble = true;
    nav = 'bubble';
  }
  onMount(() => {
    if (!isMobile) return;
    startBubbleIfWanted();
    bubble.status().then((s) => s.tapped && fromBubble()).catch(() => {});
    const l = bubble.onTap(() => bubble.status().then(fromBubble).catch(fromBubble));
    const h = bubble.onHidden(() => (bubble.wanted = false));
    return () => {
      l.then((x) => x.unregister()).catch(() => {});
      h.then((x) => x.unregister()).catch(() => {});
    };
  });

  onMount(() => {
    refresh();
    const subs = [
      on('locked', refresh),
      on('unlocked', refresh),
      on('vault-available', refresh),
      on('settings-changed', refresh),
      on('sync-status', (s) => status && (status = { ...status, sync: s })),
      on('navigate', (r: string) => (nav = r)),
    ];
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onScheme = () => refresh();
    mq.addEventListener('change', onScheme);
    return () => {
      mq.removeEventListener('change', onScheme);
      subs.forEach((p) => p.then((u) => u()));
    };
  });
</script>

<svelte:window onkeydown={noteActivity} onpointerdown={noteActivity} />

{#if !status}
  <div class="loading">Perecix Safe</div>
{:else if !status.exists}
  <Setup {status} onDone={refresh} />
{:else if !status.unlocked}
  <Unlock {status} onDone={refresh} />
{:else}
  <Main {status} bind:route={nav} />
{/if}

<style>
  .loading {
    height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--muted);
  }
</style>
