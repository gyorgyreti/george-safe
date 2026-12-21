<script lang="ts">
  import { api, errText, colorFor, initial, type Summary } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { view, selected, onSelect, onNew }: { view: string; selected: string | null; onSelect: (id: string) => void; onNew: () => void } = $props();

  let items = $state<Summary[]>([]);
  let query = $state('');
  let error = $state('');
  let dragId = $state<string | null>(null);
  let overId = $state<string | null>(null);
  let sort = $state<'manual' | 'alpha' | 'recent'>('manual');

  const reorderable = $derived(view === 'tab' && sort === 'manual' && !query);
  const title = $derived(
    view === 'favorites' ? 'Kedvencek' : view === 'tab' ? 'A fülön' : view === 'trash' ? 'Kuka' : view.startsWith('tag:') ? `#${view.slice(4)}` : 'Minden elem',
  );

  async function load() {
    try {
      items = await api.list(view, query);
      if (view === 'tab') sort = (await api.getShared()).tab_sort;
      error = '';
    } catch (e) {
      error = errText(e);
    }
  }

  $effect(() => {
    void query;
    load();
  });

  async function drop(target: string) {
    if (!dragId || dragId === target) return;
    const ids = items.map((i) => i.id);
    const from = ids.indexOf(dragId);
    const to = ids.indexOf(target);
    ids.splice(to, 0, ids.splice(from, 1)[0]);
    items = ids.map((id) => items.find((i) => i.id === id)!);
    dragId = overId = null;
    await api.setTabOrder(ids);
  }

  async function emptyTrash() {
    const { ask } = await import('@tauri-apps/plugin-dialog');
    if (await ask(`A kukában lévő ${items.length} bejegyzés véglegesen törlődik. Ez nem vonható vissza.`, { title: 'Kuka ürítése', kind: 'warning', okLabel: 'Végleges törlés', cancelLabel: 'Mégse' })) {
      await api.emptyTrash();
      load();
    }
  }
</script>

<section class="list" aria-label={title}>
  <div class="top">
    <label class="search">
      <Icon name="search" size={15} />
      <input bind:value={query} placeholder="Keresés: {title.toLowerCase()}" aria-label="Keresés" spellcheck="false" />
    </label>
    {#if view !== 'trash'}
      <button class="add" aria-label="Új bejegyzés" title="Új bejegyzés" onclick={onNew}><Icon name="plus" size={18} stroke={2.4} /></button>
    {/if}
  </div>
  {#if view === 'tab'}
    <div class="hint">{reorderable ? 'Húzd a sorokat a fülön mutatott sorrendhez.' : sort === 'alpha' ? 'Sorrend: betűrendben (Beállítások › Fül és panel)' : sort === 'recent' ? 'Sorrend: legutóbb használt elöl' : 'Keresés közben a sorrend nem módosítható.'}</div>
  {:else if view === 'trash' && items.length}
    <div class="hint row">A kukából 30 nap után véglegesen törlődnek. <button class="btn small danger" onclick={emptyTrash}>Kuka ürítése</button></div>
  {/if}
  {#if error}<div class="error pad">{error}</div>{/if}
  <div class="items" role="listbox" aria-label={title}>
    {#each items as it (it.id)}
      <div
        class="item"
        class:active={it.id === selected}
        class:over={overId === it.id && dragId !== it.id}
        role="option"
        aria-selected={it.id === selected}
        tabindex="0"
        draggable={reorderable}
        ondragstart={() => (dragId = it.id)}
        ondragover={(e) => {
          if (reorderable) {
            e.preventDefault();
            overId = it.id;
          }
        }}
        ondragend={() => (dragId = overId = null)}
        ondrop={() => drop(it.id)}
        onclick={() => onSelect(it.id)}
        onkeydown={(e) => e.key === 'Enter' && onSelect(it.id)}
      >
        {#if reorderable}<span class="grip"><Icon name="drag" size={14} /></span>{/if}
        <div class="avatar" style="width:32px;height:32px;background:{colorFor(it.title, it.color)}">{initial(it.title)}</div>
        <div class="txt">
          <div class="t">{it.title}{#if it.favorite}<span class="star"><Icon name="star" size={12} fill /></span>{/if}</div>
          <div class="u">{it.username || it.url || ' '}</div>
        </div>
        {#if it.on_tab && view !== 'tab'}<span class="tabmark" title="A fülön látszik"><Icon name="tab" size={14} /></span>{/if}
      </div>
    {:else}
      <div class="empty">{query ? 'Nincs találat.' : view === 'trash' ? 'A kuka üres.' : view === 'tab' ? 'Még nincs bejegyzés a fülön.' : 'Még nincs bejegyzés.'}</div>
    {/each}
  </div>
</section>

<style>
  .list {
    width: 340px;
    flex: none;
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    background: var(--surface);
  }
  .top {
    padding: 14px;
    display: flex;
    gap: 8px;
    border-bottom: 1px solid var(--border);
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: 9px;
    color: var(--faint);
    min-width: 0;
  }
  .search input {
    border: 0;
    outline: none;
    flex: 1;
    min-width: 0;
    background: transparent;
    color: var(--text);
  }
  .add {
    width: 38px;
    height: 38px;
    border: 0;
    border-radius: 9px;
    background: var(--accent);
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .add:hover {
    background: var(--accent-hover);
  }
  .hint {
    font-size: 12px;
    color: var(--muted);
    padding: 10px 16px 4px;
  }
  .hint.row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .pad {
    padding: 8px 16px;
  }
  .items {
    overflow-y: auto;
    flex: 1;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 16px;
    border-left: 3px solid transparent;
    cursor: pointer;
  }
  .item:hover {
    background: var(--surface-2);
  }
  .item.active {
    background: var(--accent-softer);
    border-left-color: var(--accent);
  }
  .item.over {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .grip {
    color: var(--faint);
    display: flex;
    cursor: grab;
  }
  .txt {
    flex: 1;
    min-width: 0;
  }
  .t {
    font-weight: 500;
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .star {
    color: #b45309;
    display: flex;
  }
  .u {
    font-size: 12.5px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tabmark {
    color: var(--accent);
    display: flex;
  }
  .empty {
    padding: 32px 16px;
    color: var(--muted);
    text-align: center;
  }
</style>
