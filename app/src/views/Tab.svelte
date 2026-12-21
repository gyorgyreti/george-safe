<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Menu } from '@tauri-apps/api/menu';
  import { api, on, type LocalSettings } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { route = '' }: { route?: string } = $props();
  void route;

  let settings = $state<LocalSettings | null>(null);
  let unlocked = $state(false);
  let open = $state(false);
  let edge = $derived(settings?.tab_edge ?? 'right');

  let downAt: { x: number; y: number } | null = null;
  let dragging = false;

  async function refresh() {
    settings = await api.getSettings();
    unlocked = (await api.status()).unlocked;
  }

  onMount(() => {
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    refresh();
    const subs = [
      on('settings-changed', refresh),
      on('tab-edge', refresh),
      on('locked', () => (unlocked = false)),
      on('unlocked', () => (unlocked = true)),
      on('panel-state', (v: boolean) => (open = v)),
    ];
    return () => subs.forEach((p) => p.then((u) => u()));
  });

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    downAt = { x: e.screenX, y: e.screenY };
    dragging = false;
  }

  async function move(e: PointerEvent) {
    if (!downAt || dragging) return;
    if (Math.abs(e.screenX - downAt.x) + Math.abs(e.screenY - downAt.y) > 4) {
      dragging = true;
      downAt = null;
      await api.panelClose();
      await getCurrentWindow().startDragging();
    }
  }

  function up() {
    if (downAt && !dragging) api.panelToggleFromTab();
    downAt = null;
  }

  async function menu(e: MouseEvent) {
    e.preventDefault();
    const m = await Menu.new({
      items: [
        { id: 'editor', text: 'Szerkesztő megnyitása', action: () => api.openEditor() },
        { id: 'lock', text: 'Zárolás', enabled: unlocked, action: () => api.lock() },
        { id: 'settings', text: 'Beállítások', action: () => api.openEditor('settings/tab') },
        {
          id: 'hide',
          text: 'Fül elrejtése',
          action: async () => {
            const s = await api.getSettings();
            await api.setSettings({ ...s, tab_visible: false });
          },
        },
      ],
    });
    await m.popup();
  }
</script>

<div
  class="tab {edge}"
  class:open
  style="background: {settings?.tab_color ?? '#0F172A'}; opacity: {open ? 1 : (settings?.tab_opacity ?? 0.85)}"
  role="button"
  tabindex="-1"
  aria-label="George Safe fül"
  title="George Safe – húzd a képernyő bármelyik szélére"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  oncontextmenu={menu}
>
  <span class="icon"><Icon name={unlocked ? 'unlock' : 'lock'} size={12} stroke={2.4} /></span>
</div>

<style>
  :global(html),
  :global(body) {
    overflow: hidden;
    user-select: none;
  }
  .tab {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #f8fafc;
    cursor: grab;
    transition: opacity 0.15s;
  }
  .tab:hover {
    opacity: 1 !important;
  }
  .right {
    border-radius: 8px 0 0 8px;
  }
  .left {
    border-radius: 0 8px 8px 0;
  }
  .top {
    border-radius: 0 0 8px 8px;
  }
  .bottom {
    border-radius: 8px 8px 0 0;
  }
  .icon {
    display: flex;
    pointer-events: none;
  }
</style>
