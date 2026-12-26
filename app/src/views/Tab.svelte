<script lang="ts">
  // The tab at the edge of the screen, the same as in the other Perecix apps, in the colour chosen in the settings.
  import EdgeTab from 'perecix-common/EdgeTab.svelte';
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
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
  // While it is dragged it is not yet the one in the settings.
  let edge = $state('right');

  async function refresh() {
    settings = await api.getSettings();
    if (!drag) edge = settings.tab_edge;
    unlocked = (await api.status()).unlocked;
  }

  onMount(() => {
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    refresh();
    const subs = [
      on('settings-changed', refresh),
      on('tab-edge', (v: string) => (edge = v)),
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

  const menu = () => [
    { id: 'editor', text: tr('Szerkesztő megnyitása', 'Open editor'), action: () => void api.openEditor() },
    { id: 'lock', text: tr('Zárolás', 'Lock'), enabled: unlocked, action: () => void api.lock() },
    { id: 'settings', text: tr('Beállítások', 'Settings'), action: () => void api.openEditor('settings/tab') },
    {
      id: 'hide',
      text: tr('Fül elrejtése', 'Hide tab'),
      action: async () => {
        const s = await api.getSettings();
        await api.setSettings({ ...s, tab_visible: false });
      },
    },
  ];
</script>

<EdgeTab
  {edge}
  {open}
  {flash}
  {menu}
  dragging={drag}
  color={settings?.tab_color}
  opacity={settings?.tab_opacity}
  label={tr('Perecix Safe fül', 'Perecix Safe tab')}
  tip={tr('Perecix Safe – húzd a képernyő bármelyik szélére', 'Perecix Safe – drag it to any edge of the screen')}
  ondragstart={() => void invoke('tab_drag_start')}
  ondragend={() => void invoke('tab_drag_end')}
  ontoggle={() => void api.panelToggleFromTab()}
>
  <Icon name={unlocked ? 'unlock' : 'lock'} size={12} stroke={2.4} />
</EdgeTab>

<style>
  :global(html),
  :global(body) {
    overflow: hidden;
    user-select: none;
  }
</style>
