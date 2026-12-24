<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { api, on, fmtAgo, isMobile, type Status, type Counts } from '../lib/api';
  import { onBack, stepBack } from '../lib/back';
  import Icon from '../lib/Icon.svelte';
  import Logo from '../lib/Logo.svelte';
  import EntryList from './EntryList.svelte';
  import EntryDetail from './EntryDetail.svelte';
  import EntryForm from './EntryForm.svelte';
  import Audit from './Audit.svelte';
  import GeneratorPage from './GeneratorPage.svelte';
  import Settings from './Settings.svelte';
  import UpdateBar from './UpdateBar.svelte';
  import BubbleOffer from './BubbleOffer.svelte';

  // asking: another question is open, so the floating padlock is not offered yet.
  let { status, asking = false, route = $bindable('') }: { status: Status; asking?: boolean; route?: string } = $props();

  let locateMsg = $state('');
  let locateTimer: ReturnType<typeof setTimeout> | undefined;
  async function locate() {
    locateMsg = await api.locateTab();
    clearTimeout(locateTimer);
    locateTimer = setTimeout(() => (locateMsg = ''), 6000);
  }

  // On a narrow screen (phone) the navigation slides in as a drawer, and the list and the details
  // are shown one after the other, not side by side.
  const mq = matchMedia('(max-width: 760px)');
  let narrow = $state(mq.matches);
  let drawer = $state(false);
  onMount(() => {
    const f = () => (narrow = mq.matches);
    mq.addEventListener('change', f);
    return () => mq.removeEventListener('change', f);
  });
  function back() {
    if (editing) editing = null;
    else {
      selected = null;
      if (fromAudit) route = 'audit';
      fromAudit = false;
    }
    newUrl = '';
  }
  // The phone's Back: one step at a time, to the list of passwords.
  onBack(() => {
    if (drawer) drawer = false;
    else if (isList && (editing || selected)) back();
    else if (route && route !== 'passwords') go('passwords');
    else return false;
    return true;
  });

  let counts = $state<Counts | null>(null);
  let selected = $state<string | null>(null);
  let fromAudit = false; // the open entry was opened from the security check, so Back leads there
  let editing = $state<string | null>(null); // entry identifier or 'new'
  let listKey = $state(0);
  // From the browser extension: "new:<address>" a new entry for the page, "entry:<id>" an entry.
  let newUrl = $state('');
  $effect(() => {
    if (route.startsWith('new:')) {
      newUrl = route.slice(4);
      route = 'passwords';
      selected = null;
      editing = 'new';
    } else if (route.startsWith('entry:')) {
      const id = route.slice(6);
      route = 'passwords';
      showEntry(id);
    }
  });
  let rekeyPw = $state('');
  let rekeyErr = $state('');
  let rekeyBusy = $state(false);

  async function rekey(e: Event) {
    e.preventDefault();
    rekeyBusy = true;
    rekeyErr = '';
    try {
      await api.syncAdoptPassword(rekeyPw);
      rekeyPw = '';
    } catch (err) {
      rekeyErr = String(err);
    } finally {
      rekeyBusy = false;
    }
  }

  const view = $derived(isListRoute(route) ? route || 'passwords' : '');
  const isList = $derived(!route || route === 'passwords' || route === 'keys' || route === 'favorites' || route === 'tab' || route.startsWith('tag:'));

  async function refreshCounts() {
    try {
      counts = await api.counts();
    } catch {
      counts = null;
    }
  }

  function go(r: string) {
    drawer = false;
    fromAudit = false;
    route = r;
    editing = null;
    if (!isListRoute(r)) selected = null;
  }
  function isListRoute(r: string) {
    return !r || r === 'passwords' || r === 'keys' || r === 'favorites' || r === 'tab' || r.startsWith('tag:');
  }

  function openEntry(id: string) {
    route = route && isListRoute(route) ? route : 'passwords';
    selected = id;
    editing = null;
    fromAudit = false;
  }

  // An entry not picked from the list on screen (just saved, or from elsewhere): the list goes to its kind.
  async function showEntry(id: string) {
    openEntry(id);
    const kind = (await api.get(id).catch(() => null))?.kind;
    if (kind === undefined || selected !== id || (view !== 'passwords' && view !== 'keys')) return;
    route = kind === 'keys' ? 'keys' : 'passwords';
  }

  onMount(() => {
    refreshCounts();
    const subs = [
      on('vault-changed', () => {
        refreshCounts();
        listKey++;
      }),
    ];
    return () => subs.forEach((p) => p.then((u) => u()));
  });

  const title = $derived(
    isList && editing
      ? editing === 'new' ? tr('Új bejegyzés', 'New entry') : tr('Szerkesztés', 'Edit')
      : route === 'audit'
        ? tr('Biztonsági ellenőrzés', 'Security check')
        : route === 'generator'
          ? tr('Jelszógenerátor', 'Password generator')
          : route.startsWith('settings')
            ? tr('Beállítások', 'Settings')
            : view === 'keys'
              ? tr('Kulcsok', 'Keys')
            : view === 'favorites'
              ? tr('Kedvencek', 'Favorites')
              : view === 'tab'
                ? tr('A fülön', 'On the tab')
                : view.startsWith('tag:')
                  ? `#${view.slice(4)}`
                  : tr('Jelszavak', 'Passwords'),
  );

  const syncText = $derived(
    !status.sync.signed_in
      ? tr('Szinkron kikapcsolva', 'Sync is off')
      : status.sync.state === 'syncing'
        ? tr('Szinkronizálás…', 'Syncing…')
        : status.sync.state === 'rekey'
          ? tr('Új mesterjelszó szükséges', 'New master password needed')
          : status.sync.state === 'error' || status.sync.state === 'conflict'
          ? tr('Szinkronhiba – részletek a beállításokban', 'Sync error – see settings for details')
          : tr(`Szinkronizálva ${fmtAgo(status.sync.last_sync)} · Google`, `Synced ${fmtAgo(status.sync.last_sync)} · Google`),
  );
</script>

<UpdateBar />
<div class="shell" class:narrow>
  {#if narrow}
    <header class="topbar">
      {#if isList && (editing || selected)}
        <button class="ib" aria-label={tr('Vissza', 'Back')} onclick={stepBack}><Icon name="back" size={20} /></button>
      {:else}
        <button class="ib" aria-label={tr('Menü', 'Menu')} onclick={() => (drawer = true)}><Icon name="menu" size={20} /></button>
      {/if}
      <div class="ttl">{title}</div>
      <button class="ib" aria-label={tr('Zárolás', 'Lock')} onclick={() => api.lock()}><Icon name="lock" size={18} /></button>
    </header>
    {#if drawer}<button class="scrim" aria-label={tr('Menü bezárása', 'Close menu')} onclick={() => (drawer = false)}></button>{/if}
  {/if}
  <nav aria-label={tr('Nézetek', 'Views')} class:open={drawer}>
    <div class="brand"><Logo /></div>
    <button class="nav" class:active={view === 'passwords'} onclick={() => go('passwords')}><Icon name="grid" />{tr('Jelszavak', 'Passwords')}<span>{counts?.passwords ?? ''}</span></button>
    <button class="nav" class:active={view === 'keys'} onclick={() => go('keys')}><Icon name="key" />{tr('Kulcsok', 'Keys')}<span>{counts?.keys ?? ''}</span></button>
    <button class="nav" class:active={view === 'favorites'} onclick={() => go('favorites')}><Icon name="star" />{tr('Kedvencek', 'Favorites')}<span>{counts?.favorites ?? ''}</span></button>
    <button class="nav" class:active={view === 'tab'} onclick={() => go('tab')}><Icon name="tab" />{tr('A fülön', 'On the tab')}<span>{counts?.tab ?? ''}</span></button>
    {#if counts?.tags.length}
      <div class="sec">{tr('Címkék', 'Tags')}</div>
      {#each counts.tags as [t, n]}
        <button class="nav" class:active={view === `tag:${t}`} onclick={() => go(`tag:${t}`)}><Icon name="tag" />#{t}<span>{n}</span></button>
      {/each}
    {/if}
    <div class="sec">{tr('Eszközök', 'Tools')}</div>
    <button class="nav" class:active={route === 'audit'} onclick={() => go('audit')}><Icon name="shield" />{tr('Biztonsági ellenőrzés', 'Security check')}{#if counts?.findings}<span class="warn">{counts.findings}</span>{/if}</button>
    <button class="nav" class:active={route === 'generator'} onclick={() => go('generator')}><Icon name="dice" />{tr('Jelszógenerátor', 'Password generator')}</button>
    <div class="grow"></div>
    <div class="sync" title={status.sync.error || ''}><Icon name="cloud" size={14} />{syncText}</div>
    {#if !isMobile}<button class="nav" onclick={locate} title={locateMsg}><Icon name="tab" />{tr('Hol a fül?', 'Where is the tab?')}</button>{/if}
    {#if locateMsg}<div class="locate" role="status">{locateMsg}</div>{/if}
    <button class="nav" class:active={route.startsWith('settings')} onclick={() => go('settings')}><Icon name="settings" />{tr('Beállítások', 'Settings')}</button>
    <button class="nav" onclick={() => api.lock()}><Icon name="lock" />{tr('Zárolás', 'Lock')}</button>
  </nav>

  {#if status.sync.state === 'rekey'}
    <form class="rekey" onsubmit={rekey}>
      <strong>{tr('A mesterjelszó egy másik gépen megváltozott.', 'The master password was changed on another device.')}</strong>
      <span>{tr('Add meg az új mesterjelszót a szinkron folytatásához. Az itteni, még fel nem töltött változások megmaradnak.', 'Enter the new master password to continue syncing. Changes made here that are not uploaded yet are kept.')}</span>
      <input type="password" bind:value={rekeyPw} placeholder={tr('Új mesterjelszó', 'New master password')} aria-label={tr('Új mesterjelszó', 'New master password')} autocomplete="current-password" />
      <button class="btn primary" disabled={rekeyBusy || !rekeyPw}>{rekeyBusy ? tr('Folyamatban…', 'In progress…') : tr('Folytatás', 'Continue')}</button>
      {#if rekeyErr}<span class="error">{rekeyErr}</span>{/if}
    </form>
  {/if}
  {#if isMobile && !asking && isList && !editing && !selected}<BubbleOffer />{/if}
  {#if isList}
    {#key listKey}
      <EntryList hidden={narrow && !!(editing || selected)} {view} {selected} onSelect={openEntry} onNew={() => ((newUrl = ''), (editing = 'new'), (selected = null))} />
    {/key}
    <main class="detail" class:hide={narrow && !editing && !selected}>
      {#if editing}
        {#key editing + newUrl}
          <EntryForm
            id={editing === 'new' ? null : editing}
            url={editing === 'new' ? newUrl : ''}
            newKind={view === 'keys' ? 'keys' : ''}
            onSaved={(id) => ((newUrl = ''), showEntry(id))}
            onCancel={() => ((editing = null), (newUrl = ''))}
          />
        {/key}
      {:else if selected}
        {#key selected + listKey}
          <EntryDetail id={selected} onEdit={() => (editing = selected)} onGone={() => (selected = null)} />
        {/key}
      {:else}
        <div class="placeholder">
          <p>{tr('Válassz egy bejegyzést, vagy hozz létre újat.', 'Select an entry or create a new one.')}</p>
          <button class="btn primary" onclick={() => (editing = 'new')}><Icon name="plus" />{tr('Új bejegyzés', 'New entry')}</button>
        </div>
      {/if}
    </main>
  {:else if route === 'audit'}
    <main class="page"><Audit onOpen={(id) => (showEntry(id), (fromAudit = true))} /></main>
  {:else if route === 'generator'}
    <main class="page"><GeneratorPage /></main>
  {:else}
    <main class="page"><Settings {status} page={route.split('/')[1] || 'general'} onPage={(p) => (route = `settings/${p}`)} /></main>
  {/if}
</div>

<style>
  .topbar {
    display: flex;
    align-items: center;
    gap: 6px;
    height: calc(52px + env(safe-area-inset-top));
    flex: none;
    padding: 0 6px;
    background: var(--nav-bg);
    color: var(--nav-text);
    border-bottom: 1px solid var(--nav-border);
    padding-top: env(safe-area-inset-top);
  }
  .topbar .ttl {
    flex: 1;
    font-weight: 600;
    font-size: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ib {
    width: 44px;
    height: 44px;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: inherit;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 30;
    border: 0;
    background: rgb(0 0 0 / 0.45);
  }
  .shell.narrow {
    flex-direction: column;
  }
  .shell.narrow nav {
    position: fixed;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: 31;
    padding-top: calc(14px + env(safe-area-inset-top));
    padding-bottom: calc(14px + env(safe-area-inset-bottom));
    width: min(290px, 84vw);
    transform: translateX(-105%);
    transition: transform 0.18s ease;
    box-shadow: var(--shadow);
  }
  .shell.narrow nav.open {
    transform: none;
  }
  .shell.narrow .nav {
    min-height: 44px;
  }
  .shell.narrow :global(.list) {
    width: auto;
    flex: 1;
    min-height: 0;
    border-right: 0;
  }
  .shell.narrow .detail,
  .shell.narrow .page {
    flex: 1;
    min-height: 0;
  }
  .shell.narrow .hide {
    display: none;
  }
  .shell.narrow .rekey {
    left: 12px;
    right: 12px;
  }
  .locate {
    font-size: 12px;
    line-height: 1.4;
    color: var(--accent-ink);
    padding: 2px 12px 8px 38px;
  }
  .shell {
    display: flex;
    height: 100vh;
    overflow: hidden;
    background: var(--surface);
  }
  nav {
    width: 236px;
    flex: none;
    background: var(--nav-bg);
    color: var(--nav-text);
    border-right: 1px solid var(--nav-border);
    padding: 14px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-y: auto;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px 16px;
    font-weight: 700;
    font-size: 16px;
    color: var(--nav-text);
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    border: 0;
    background: transparent;
    color: var(--nav-text);
    text-align: left;
    min-height: 36px;
  }
  .nav span {
    margin-left: auto;
    color: var(--nav-muted);
    font-size: 12.5px;
  }
  .nav span.warn {
    color: var(--warn-ink);
  }
  .nav:hover {
    background: var(--nav-hover);
  }
  .nav.active {
    background: var(--nav-active);
    color: var(--accent-ink);
    font-weight: 600;
  }
  .nav.active span {
    color: var(--accent-ink);
  }
  .sec {
    font-size: 11.5px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--nav-muted);
    padding: 16px 10px 4px;
  }
  .grow {
    flex: 1;
    min-height: 16px;
  }
  .sync {
    font-size: 12px;
    color: var(--nav-muted);
    padding: 8px 10px;
    display: flex;
    gap: 6px;
    align-items: center;
    line-height: 1.3;
  }
  .rekey {
    position: fixed;
    left: 252px;
    right: 16px;
    bottom: 16px;
    z-index: 10;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 14px 16px;
    border-radius: 12px;
    background: var(--warn-bg);
    color: var(--warn-ink);
    box-shadow: var(--shadow);
  }
  .rekey input {
    height: 36px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    background: var(--surface);
    color: var(--text);
  }
  .detail {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }
  .page {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    background: var(--bg);
  }
  .placeholder {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--muted);
  }
</style>
