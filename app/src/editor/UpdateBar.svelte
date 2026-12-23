<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { api, on, errText, isMobile, type UpdateInfo } from '../lib/api';

  let upd = $state<UpdateInfo | null>(null);
  let busy = $state(false);
  let progress = $state('');
  let error = $state('');
  let hidden = $state(false);

  onMount(() => {
    api.updatePending().then((u) => (upd = u));
    const subs = [
      on('update-available', (u: UpdateInfo) => {
        upd = u;
        hidden = false;
      }),
      on('update-progress', (p: { done: number; total: number | null }) => {
        progress = p.total ? `${Math.round((p.done / p.total) * 100)}%` : `${Math.round(p.done / 1024)} KB`;
      }),
    ];
    return () => subs.forEach((s) => s.then((u) => u()));
  });

  async function install() {
    busy = true;
    error = '';
    try {
      await api.updateInstall();
      if (isMobile) busy = false;
    } catch (e) {
      error = errText(e);
      busy = false;
    }
  }
</script>

{#if upd && !hidden}
  <div class="bar" role="status">
    <strong>{tr(`Elérhető a Perecix Safe ${upd.version}`, `Perecix Safe ${upd.version} is available`)}</strong>
    {#if isMobile}
      <span>{tr(`(most: ${upd.current}). Töltsd le az új APK-t, és nyisd meg: a meglévőre települ, a széf és a beállítások megmaradnak.`, `(now: ${upd.current}). Download the new APK and open it: it installs over the current one, and your vault and settings are kept.`)}</span>
    {:else}
      <span>{tr(`(most: ${upd.current}). A frissítés a meglévőre települ, a széf és a beállítások megmaradnak; utána a program újraindul.`, `(now: ${upd.current}). The update installs over the current one, and your vault and settings are kept. The app restarts afterwards.`)}</span>
    {/if}
    {#if error}<span class="error">{error}</span>{/if}
    <span class="grow"></span>
    {#if !busy}<button class="btn small" onclick={() => (hidden = true)}>{tr('Később', 'Later')}</button>{/if}
    <button class="btn small primary" onclick={install} disabled={busy}>{isMobile ? tr('Letöltés', 'Download') : busy ? tr(`Frissítés… ${progress}`, `Updating… ${progress}`) : tr('Frissítés most', 'Update now')}</button>
  </div>
{/if}

<style>
  .bar {
    position: fixed;
    top: 12px;
    left: 252px;
    right: 16px;
    z-index: 20;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent-ink);
    box-shadow: var(--shadow);
    font-size: 13px;
  }
  .grow {
    flex: 1;
  }
</style>
