<script lang="ts">
  import { onMount } from 'svelte';
  import { api, on, applyTheme, noteActivity, type Status } from '../lib/api';
  import Setup from '../editor/Setup.svelte';
  import Unlock from '../editor/Unlock.svelte';
  import Main from '../editor/Main.svelte';
  import { isMobile } from '../lib/api';
  import { handleBack } from '../lib/back';
  import { bubble, startBubbleIfWanted } from '../lib/bubble';

  let { route = '' }: { route?: string } = $props();

  let status = $state<Status | null>(null);
  let nav = $state(route);

  // Quick unlock comes up by itself only when the window is opened, never because the vault was locked: a prompt
  // right after locking would unlock it again. After a lock it is offered once, when the window is next opened.
  let offer = $state(true);
  let offerWhenOpened = false;
  let shownAt = 0;
  let unlockView = $state<{ offerQuick: () => void }>();

  function onLocked(p: { auto: boolean } | null) {
    // Android stops the app in the background, so an automatic lock that is due comes only just after the app is opened again.
    offer = isMobile && !!p?.auto && document.visibilityState === 'visible' && Date.now() - shownAt < 3000;
    offerWhenOpened = !offer;
    refresh();
  }

  function onOpened() {
    shownAt = Date.now();
    if (!offerWhenOpened) return;
    offerWhenOpened = false;
    if (unlockView) unlockView.offerQuick();
    else offer = true;
  }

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
    handleBack();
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
      on('locked', onLocked),
      on('editor-opened', onOpened),
      on('unlocked', refresh),
      on('vault-available', refresh),
      on('settings-changed', refresh),
      on('sync-status', (s) => status && (status = { ...status, sync: s })),
      on('navigate', (r: string) => (nav = r)),
    ];
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onScheme = () => refresh();
    mq.addEventListener('change', onScheme);
    const onVisible = () => isMobile && document.visibilityState === 'visible' && onOpened();
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      mq.removeEventListener('change', onScheme);
      document.removeEventListener('visibilitychange', onVisible);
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
  <Unlock bind:this={unlockView} {status} {offer} onDone={refresh} />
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
