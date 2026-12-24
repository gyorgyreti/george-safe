<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { Menu } from '@tauri-apps/api/menu';
  import { api, on, type LocalSettings } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { route = '' }: { route?: string } = $props();
  void route;

  let settings = $state<LocalSettings | null>(null);
  let unlocked = $state(false);
  let open = $state(false);
  let drag = $state(false);
  let flash = $state(false);
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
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
      on('tab-dragging', (v: boolean) => (drag = v)),
      on('tab-locate', () => {
        flash = false;
        clearTimeout(flashTimer);
        requestAnimationFrame(() => (flash = true));
        flashTimer = setTimeout(() => (flash = false), 3000);
      }),
    ];
    return () => subs.forEach((p) => p.then((u) => u()));
  });

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    downAt = { x: e.screenX, y: e.screenY };
    dragging = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (!downAt || dragging) return;
    if (Math.abs(e.screenX - downAt.x) + Math.abs(e.screenY - downAt.y) > 4) {
      dragging = true;
      // The app follows the dragging: the tab always jumps where it would land when let go.
      invoke('tab_drag_start');
    }
  }

  function up() {
    if (dragging) invoke('tab_drag_end');
    else if (downAt) api.panelToggleFromTab();
    downAt = null;
    dragging = false;
  }

  async function menu(e: MouseEvent) {
    e.preventDefault();
    const m = await Menu.new({
      items: [
        { id: 'editor', text: tr('Szerkesztő megnyitása', 'Open editor'), action: () => api.openEditor() },
        { id: 'lock', text: tr('Zárolás', 'Lock'), enabled: unlocked, action: () => api.lock() },
        { id: 'settings', text: tr('Beállítások', 'Settings'), action: () => api.openEditor('settings/tab') },
        {
          id: 'hide',
          text: tr('Fül elrejtése', 'Hide tab'),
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
  class:drag
  class:flash
  style="background: {drag ? '#4E7364' : (settings?.tab_color ?? '#141414')}; opacity: {open || drag || flash ? 1 : (settings?.tab_opacity ?? 0.85)}"
  role="button"
  tabindex="-1"
  aria-label={tr('Perecix Safe fül', 'Perecix Safe tab')}
  title={tr('Perecix Safe – húzd a képernyő bármelyik szélére', 'Perecix Safe – drag it to any edge of the screen')}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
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
  .flash {
    animation: flash 0.5s ease-in-out 6;
  }
  @keyframes flash {
    0%,
    100% {
      filter: none;
      box-shadow: inset 0 0 0 2px #a9cdbe;
    }
    50% {
      filter: brightness(2.2) saturate(1.6);
      box-shadow: inset 0 0 0 3px #fbbf24;
    }
  }
  .drag {
    cursor: grabbing;
    box-shadow: inset 0 0 0 2px #a9cdbe;
  }
</style>
