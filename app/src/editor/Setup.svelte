<script lang="ts">
  import { onMount } from 'svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import { api, on, errText, type Status } from '../lib/api';
  import Icon from '../lib/Icon.svelte';
  import Strength from './Strength.svelte';

  let { status, onDone }: { status: Status; onDone: () => void } = $props();

  let mode = $state<'choose' | 'new' | 'google'>('choose');
  let pw1 = $state('');
  let pw2 = $state('');
  let error = $state('');
  let busy = $state(false);
  let waiting = $state(false);

  async function create(e: Event) {
    e.preventDefault();
    error = '';
    if (pw1.length < 8) return (error = 'A mesterjelszó legalább 8 karakter legyen.');
    if (pw1 !== pw2) return (error = 'A két jelszó nem egyezik.');
    busy = true;
    try {
      await api.createVault(pw1);
      pw1 = pw2 = '';
      onDone();
    } catch (err) {
      error = errText(err);
    } finally {
      busy = false;
    }
  }

  async function google() {
    error = '';
    busy = true;
    try {
      await api.syncLogin();
      waiting = true;
    } catch (err) {
      error = errText(err);
    } finally {
      busy = false;
    }
  }

  async function loadClient() {
    const path = await open({ filters: [{ name: 'Google OAuth-kliens', extensions: ['json'] }] });
    if (typeof path === 'string') {
      try {
        await api.installGoogleClient(path);
        onDone();
      } catch (err) {
        error = errText(err);
      }
    }
  }

  onMount(() => {
    const u = on('sync-status', (s) => {
      if (waiting && s.state === 'idle' && !s.remote_exists) {
        error = 'Ebben a Google-fiókban még nincs George Safe széf. Hozz létre egy újat: a szinkron utána automatikusan feltölti.';
        waiting = false;
        mode = 'new';
      }
      if (s.state === 'error' && waiting) {
        error = s.error;
        waiting = false;
      }
    });
    return () => u.then((f) => f());
  });
</script>

<div class="wrap">
  <div class="box">
    <div class="brand"><div class="logo"><Icon name="lock" size={20} stroke={2.4} /></div><h1>George Safe</h1></div>

    {#if mode === 'choose'}
      <p class="muted">Üdv! Ezen a gépen még nincs széf. Hozz létre egy újat, vagy töltsd le a meglévőt a Google-fiókodból.</p>
      <div class="choices">
        <button class="choice" onclick={() => (mode = 'new')}>
          <strong>Új széf létrehozása</strong>
          <span>Első gépen ezt válaszd. Később bekapcsolhatod a Google-szinkront.</span>
        </button>
        <button class="choice" onclick={() => (mode = 'google')}>
          <strong>Meglévő széf a Google-fiókomból</strong>
          <span>Ha egy másik gépeden már használod a George Safe-et szinkronnal.</span>
        </button>
      </div>
    {:else if mode === 'new'}
      <form onsubmit={create}>
        <h2>Új széf</h2>
        <label class="field"><span>Mesterjelszó</span><input type="password" bind:value={pw1} autocomplete="new-password" /></label>
        <Strength password={pw1} />
        <label class="field"><span>Mesterjelszó még egyszer</span><input type="password" bind:value={pw2} autocomplete="new-password" /></label>
        <p class="warn">Ha a mesterjelszót elfelejted, a széf tartalma nem állítható helyre. Feloldás után érdemes helyreállító kulcsot is készíteni (Beállítások › Biztonság).</p>
        {#if error}<div class="error" role="alert">{error}</div>{/if}
        <div class="actions">
          <button type="button" class="btn" onclick={() => ((mode = 'choose'), (error = ''))}>Vissza</button>
          <button type="submit" class="btn primary" disabled={busy}>{busy ? 'Létrehozás…' : 'Széf létrehozása'}</button>
        </div>
      </form>
    {:else}
      <h2>Meglévő széf letöltése</h2>
      {#if !status.sync.client_configured}
        <p class="muted">A Google-bejelentkezéshez kell egy OAuth-kliensfájl (google_client.json). A telepítőbe épített kliens hiányzik, ezért töltsd be kézzel.</p>
        <button class="btn" onclick={loadClient}>google_client.json betöltése…</button>
      {:else if waiting}
        <p class="muted">Bejelentkezve{status.sync.email ? `: ${status.sync.email}` : ''}. A széf letöltése folyamatban…</p>
      {:else}
        <p class="muted">A böngészőben megnyílik a Google-bejelentkezés. Engedélyezd a Drive-hozzáférést is: a program csak a saját rejtett mappáját látja.</p>
        <button class="btn primary" onclick={google} disabled={busy}>{busy ? 'Várakozás a bejelentkezésre…' : 'Bejelentkezés Google-lel'}</button>
      {/if}
      {#if error}<div class="error" role="alert">{error}</div>{/if}
      <div class="actions"><button class="btn" onclick={() => ((mode = 'choose'), (error = ''))}>Vissza</button></div>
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
    max-width: 460px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 32px;
    display: flex;
    flex-direction: column;
    gap: 16px;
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
  h2 {
    margin: 0;
    font-size: 18px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .choice {
    text-align: left;
    padding: 16px;
    border: 1px solid var(--border-strong);
    border-radius: 12px;
    background: var(--surface);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .choice:hover {
    border-color: var(--accent);
    background: var(--accent-softer);
  }
  .choice span {
    color: var(--muted);
    font-size: 13px;
  }
  .warn {
    margin: 0;
    font-size: 13px;
    color: var(--warn-ink);
    background: var(--warn-bg);
    padding: 10px 12px;
    border-radius: 9px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
</style>
