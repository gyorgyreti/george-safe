<script lang="ts">
  import { onMount } from 'svelte';
  import { api, on, fmtAgo, type Status, type Counts } from '../lib/api';
  import Icon from '../lib/Icon.svelte';
  import EntryList from './EntryList.svelte';
  import EntryDetail from './EntryDetail.svelte';
  import EntryForm from './EntryForm.svelte';
  import Audit from './Audit.svelte';
  import GeneratorPage from './GeneratorPage.svelte';
  import Settings from './Settings.svelte';
  import UpdateBar from './UpdateBar.svelte';

  let { status, route = $bindable('') }: { status: Status; route?: string } = $props();

  let locateMsg = $state('');
  let locateTimer: ReturnType<typeof setTimeout> | undefined;
  async function locate() {
    locateMsg = await api.locateTab();
    clearTimeout(locateTimer);
    locateTimer = setTimeout(() => (locateMsg = ''), 6000);
  }

  let counts = $state<Counts | null>(null);
  let selected = $state<string | null>(null);
  let editing = $state<string | null>(null); // bejegyzés-azonosító vagy 'new'
  let listKey = $state(0);
  // A böngészőbővítményből: „new:<cím>” új bejegyzés az oldalhoz, „entry:<id>” egy bejegyzés.
  let newUrl = $state('');
  $effect(() => {
    if (route.startsWith('new:')) {
      newUrl = route.slice(4);
      route = 'all';
      selected = null;
      editing = 'new';
    } else if (route.startsWith('entry:')) {
      const id = route.slice(6);
      route = 'all';
      selected = id;
      editing = null;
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

  const view = $derived(isListRoute(route) ? route || 'all' : '');
  const isList = $derived(!route || route === 'all' || route === 'favorites' || route === 'tab' || route.startsWith('tag:'));

  async function refreshCounts() {
    try {
      counts = await api.counts();
    } catch {
      counts = null;
    }
  }

  function go(r: string) {
    route = r;
    editing = null;
    if (!isListRoute(r)) selected = null;
  }
  function isListRoute(r: string) {
    return !r || r === 'all' || r === 'favorites' || r === 'tab' || r.startsWith('tag:');
  }

  function openEntry(id: string) {
    route = route && isListRoute(route) ? route : 'all';
    selected = id;
    editing = null;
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

  const syncText = $derived(
    !status.sync.signed_in
      ? 'Szinkron kikapcsolva'
      : status.sync.state === 'syncing'
        ? 'Szinkronizálás…'
        : status.sync.state === 'rekey'
          ? 'Új mesterjelszó szükséges'
          : status.sync.state === 'error' || status.sync.state === 'conflict'
          ? 'Szinkronhiba – részletek a beállításokban'
          : `Szinkronizálva ${fmtAgo(status.sync.last_sync)} · Google`,
  );
</script>

<UpdateBar />
<div class="shell">
  <nav aria-label="Nézetek">
    <div class="brand"><div class="logo"><Icon name="lock" size={15} stroke={2.4} /></div>George Safe</div>
    <button class="nav" class:active={view === 'all'} onclick={() => go('all')}><Icon name="grid" />Minden elem<span>{counts?.all ?? ''}</span></button>
    <button class="nav" class:active={view === 'favorites'} onclick={() => go('favorites')}><Icon name="star" />Kedvencek<span>{counts?.favorites ?? ''}</span></button>
    <button class="nav" class:active={view === 'tab'} onclick={() => go('tab')}><Icon name="tab" />A fülön<span>{counts?.tab ?? ''}</span></button>
    {#if counts?.tags.length}
      <div class="sec">Címkék</div>
      {#each counts.tags as [t, n]}
        <button class="nav" class:active={view === `tag:${t}`} onclick={() => go(`tag:${t}`)}><Icon name="tag" />#{t}<span>{n}</span></button>
      {/each}
    {/if}
    <div class="sec">Eszközök</div>
    <button class="nav" class:active={route === 'audit'} onclick={() => go('audit')}><Icon name="shield" />Biztonsági ellenőrzés{#if counts?.findings}<span class="warn">{counts.findings}</span>{/if}</button>
    <button class="nav" class:active={route === 'generator'} onclick={() => go('generator')}><Icon name="dice" />Jelszógenerátor</button>
    <div class="grow"></div>
    <div class="sync" title={status.sync.error || ''}><Icon name="cloud" size={14} />{syncText}</div>
    <button class="nav" onclick={locate} title={locateMsg}><Icon name="tab" />Hol a fül?</button>
    {#if locateMsg}<div class="locate" role="status">{locateMsg}</div>{/if}
    <button class="nav" class:active={route.startsWith('settings')} onclick={() => go('settings')}><Icon name="settings" />Beállítások</button>
    <button class="nav" onclick={() => api.lock()}><Icon name="lock" />Zárolás</button>
  </nav>

  {#if status.sync.state === 'rekey'}
    <form class="rekey" onsubmit={rekey}>
      <strong>A mesterjelszó egy másik gépen megváltozott.</strong>
      <span>Add meg az új mesterjelszót a szinkron folytatásához. Az itteni, még fel nem töltött változások megmaradnak.</span>
      <input type="password" bind:value={rekeyPw} placeholder="Új mesterjelszó" aria-label="Új mesterjelszó" autocomplete="current-password" />
      <button class="btn primary" disabled={rekeyBusy || !rekeyPw}>{rekeyBusy ? 'Folyamatban…' : 'Folytatás'}</button>
      {#if rekeyErr}<span class="error">{rekeyErr}</span>{/if}
    </form>
  {/if}
  {#if isList}
    {#key listKey}
      <EntryList {view} {selected} onSelect={openEntry} onNew={() => ((newUrl = ''), (editing = 'new'), (selected = null))} />
    {/key}
    <main class="detail">
      {#if editing}
        {#key editing + newUrl}
          <EntryForm
            id={editing === 'new' ? null : editing}
            url={editing === 'new' ? newUrl : ''}
            onSaved={(id) => ((editing = null), (newUrl = ''), (selected = id))}
            onCancel={() => ((editing = null), (newUrl = ''))}
          />
        {/key}
      {:else if selected}
        {#key selected + listKey}
          <EntryDetail id={selected} onEdit={() => (editing = selected)} onGone={() => (selected = null)} />
        {/key}
      {:else}
        <div class="placeholder">
          <p>Válassz egy bejegyzést, vagy hozz létre újat.</p>
          <button class="btn primary" onclick={() => (editing = 'new')}><Icon name="plus" />Új bejegyzés</button>
        </div>
      {/if}
    </main>
  {:else if route === 'audit'}
    <main class="page"><Audit onOpen={openEntry} /></main>
  {:else if route === 'generator'}
    <main class="page"><GeneratorPage /></main>
  {:else}
    <main class="page"><Settings {status} page={route.split('/')[1] || 'general'} onPage={(p) => (route = `settings/${p}`)} /></main>
  {/if}
</div>

<style>
  .locate {
    font-size: 12px;
    line-height: 1.4;
    color: #99f6e4;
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
    color: #f8fafc;
  }
  .logo {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: #0f766e;
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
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
    color: #fcd34d;
  }
  .nav:hover {
    background: #1e293b;
  }
  .nav.active {
    background: var(--nav-active);
    color: #f8fafc;
    font-weight: 600;
  }
  .nav.active span {
    color: #99f6e4;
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
