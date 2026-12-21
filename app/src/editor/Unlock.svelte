<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errText, type Status, type QuickStatus } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { status, onDone }: { status: Status; onDone: () => void } = $props();

  let pw = $state('');
  let error = $state('');
  let busy = $state(false);
  let recovery = $state(false);
  let rk = $state('');
  let np1 = $state('');
  let np2 = $state('');
  let input: HTMLInputElement;

  let quick = $state<QuickStatus | null>(null);

  onMount(async () => {
    input?.focus();
    quick = await api.quickStatus().catch(() => null);
    // Az ablak megnyitásakor egyszer magától felkínálja a Hello / Touch ID feloldást.
    if (quick?.enabled && !quick.blocked) unlockQuick();
  });

  async function unlockQuick() {
    if (busy) return;
    busy = true;
    error = '';
    try {
      await api.unlockQuick();
      onDone();
    } catch (err) {
      const t = errText(err);
      if (t !== 'Megszakítva.' && t !== 'Mesterjelszó választva.') error = t;
      quick = await api.quickStatus().catch(() => null);
      input?.focus();
    } finally {
      busy = false;
    }
  }

  async function unlock(e: Event) {
    e.preventDefault();
    if (!pw || busy) return;
    busy = true;
    error = '';
    try {
      await api.unlock(pw);
      pw = '';
      onDone();
    } catch (err) {
      error = errText(err);
      pw = '';
      input?.focus();
    } finally {
      busy = false;
    }
  }

  async function useRecovery(e: Event) {
    e.preventDefault();
    error = '';
    if (np1.length < 8) return (error = 'Az új mesterjelszó legalább 8 karakter legyen.');
    if (np1 !== np2) return (error = 'A két jelszó nem egyezik.');
    busy = true;
    try {
      await api.unlockRecovery(rk, np1);
      rk = np1 = np2 = '';
      onDone();
    } catch (err) {
      error = errText(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="wrap">
  <div class="box">
    <div class="brand"><div class="logo"><Icon name="lock" size={20} stroke={2.4} /></div><h1>George Safe</h1></div>
    {#if !recovery}
      <form onsubmit={unlock}>
        <label class="field"><span>Mesterjelszó</span><input bind:this={input} type="password" bind:value={pw} autocomplete="current-password" disabled={busy} /></label>
        {#if error}<div class="error" role="alert">{error}</div>{/if}
        <button class="btn primary" type="submit" disabled={busy || !pw}>{busy ? 'Feloldás…' : 'Feloldás'}</button>
        {#if quick?.enabled}
          {#if quick.blocked}
            <p class="muted small">{quick.method}: {quick.blocked}</p>
          {:else}
            <button class="btn" type="button" onclick={unlockQuick} disabled={busy}><Icon name="lock" size={15} />Feloldás: {quick.method}</button>
          {/if}
        {/if}
      </form>
      {#if status.has_recovery}
        <button class="link" onclick={() => ((recovery = true), (error = ''))}>Elfelejtettem a mesterjelszót – feloldás helyreállító kulccsal</button>
      {/if}
      {#if status.sync.signed_in}
        <p class="muted small">Szinkron: {status.sync.email}</p>
      {/if}
    {:else}
      <form onsubmit={useRecovery}>
        <label class="field"><span>Helyreállító kulcs</span><input class="mono" bind:value={rk} placeholder="ABCD-EFGH-…" spellcheck="false" /></label>
        <label class="field"><span>Új mesterjelszó</span><input type="password" bind:value={np1} autocomplete="new-password" /></label>
        <label class="field"><span>Új mesterjelszó még egyszer</span><input type="password" bind:value={np2} autocomplete="new-password" /></label>
        {#if error}<div class="error" role="alert">{error}</div>{/if}
        <div class="actions">
          <button type="button" class="btn" onclick={() => ((recovery = false), (error = ''))}>Vissza</button>
          <button class="btn primary" type="submit" disabled={busy}>{busy ? 'Feloldás…' : 'Feloldás és új jelszó'}</button>
        </div>
      </form>
    {/if}
  </div>
</div>

<style>
  .wrap {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 32px;
  }
  .box {
    width: 100%;
    max-width: 400px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 32px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .logo {
    width: 40px;
    height: 40px;
    border-radius: 10px;
    background: var(--accent);
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  h1 {
    margin: 0;
    font-size: 24px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    padding: 0;
    text-align: left;
    font-size: 13px;
  }
  .link:hover {
    text-decoration: underline;
  }
  .small {
    font-size: 12px;
    margin: 0;
  }
</style>
