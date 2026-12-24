<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { api, on, errText, type Status } from '../lib/api';
  import { onBack } from '../lib/back';
  import Icon from '../lib/Icon.svelte';
  import Logo from '../lib/Logo.svelte';
  import Strength from './Strength.svelte';

  let { status, onDone, onPassword }: { status: Status; onDone: () => void; onPassword: (password: string) => void } = $props();

  let mode = $state<'choose' | 'new' | 'google'>('choose');
  let pw1 = $state('');
  let pw2 = $state('');
  let error = $state('');
  let busy = $state(false);
  let waiting = $state(false);

  function toChoice() {
    mode = 'choose';
    error = '';
  }
  onBack(() => {
    if (mode === 'choose') return false;
    toChoice();
    return true;
  });

  async function create(e: Event) {
    e.preventDefault();
    error = '';
    if (pw1.length < 8) return (error = tr('A mesterjelszó legalább 8 karakter legyen.', 'The master password must be at least 8 characters long.'));
    if (pw1 !== pw2) return (error = tr('A két jelszó nem egyezik.', 'The two passwords don\'t match.'));
    busy = true;
    try {
      await api.createVault(pw1);
      onPassword(pw1);
      pw1 = pw2 = '';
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
    try {
      if (await api.installGoogleClient()) onDone();
    } catch (err) {
      error = errText(err);
    }
  }

  onMount(() => {
    const u = on('sync-status', (s) => {
      if (waiting && s.state === 'idle' && !s.remote_exists) {
        error = tr('Ebben a Google-fiókban még nincs Perecix Safe széf. Hozz létre egy újat: a szinkron utána automatikusan feltölti.', 'There is no Perecix Safe vault in this Google account yet. Create a new one and sync will upload it automatically.');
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
    <div class="brand"><h1><Logo size={26} /></h1></div>

    {#if mode === 'choose'}
      <p class="muted">{tr('Üdv! Ezen a gépen még nincs széf. Hozz létre egy újat, vagy töltsd le a meglévőt a Google-fiókodból.', 'Welcome! There is no vault on this device yet. Create a new one, or download your existing one from your Google account.')}</p>
      <div class="choices">
        <button class="choice" onclick={() => (mode = 'new')}>
          <strong>{tr('Új széf létrehozása', 'Create a new vault')}</strong>
          <span>{tr('Első gépen ezt válaszd. Később bekapcsolhatod a Google-szinkront.', 'Choose this on your first device. You can turn on Google sync later.')}</span>
        </button>
        <button class="choice" onclick={() => (mode = 'google')}>
          <strong>{tr('Meglévő széf a Google-fiókomból', 'Existing vault from my Google account')}</strong>
          <span>{tr('Ha egy másik gépeden már használod a Perecix Safe-et szinkronnal.', 'If you already use Perecix Safe with sync on another device.')}</span>
        </button>
      </div>
    {:else if mode === 'new'}
      <form onsubmit={create}>
        <h2>{tr('Új széf', 'New vault')}</h2>
        <label class="field"><span>{tr('Mesterjelszó', 'Master password')}</span><input type="password" bind:value={pw1} autocomplete="new-password" /></label>
        <Strength password={pw1} />
        <label class="field"><span>{tr('Mesterjelszó még egyszer', 'Master password again')}</span><input type="password" bind:value={pw2} autocomplete="new-password" /></label>
        <p class="warn">{tr('Ha a mesterjelszót elfelejted, a széf tartalma nem állítható helyre. Feloldás után érdemes helyreállító kulcsot is készíteni (Beállítások › Biztonság).', 'If you forget the master password, the contents of the vault can\'t be recovered. After unlocking, it is a good idea to create a recovery key as well (Settings › Security).')}</p>
        {#if error}<div class="error" role="alert">{error}</div>{/if}
        <div class="actions">
          <button type="button" class="btn" onclick={toChoice}>{tr('Vissza', 'Back')}</button>
          <button type="submit" class="btn primary" disabled={busy}>{busy ? tr('Létrehozás…', 'Creating…') : tr('Széf létrehozása', 'Create vault')}</button>
        </div>
      </form>
    {:else}
      <h2>{tr('Meglévő széf letöltése', 'Download existing vault')}</h2>
      {#if !status.sync.client_configured}
        <p class="muted">{tr('A Google-bejelentkezéshez kell egy OAuth-kliensfájl (google_client.json). A telepítőbe épített kliens hiányzik, ezért töltsd be kézzel.', 'Signing in with Google needs an OAuth client file (google_client.json). The one built into the installer is missing, so load it by hand.')}</p>
        <button class="btn" onclick={loadClient}>{tr('google_client.json betöltése…', 'Load google_client.json…')}</button>
      {:else if waiting}
        <p class="muted">{tr('Bejelentkezve', 'Signed in')}{status.sync.email ? `: ${status.sync.email}` : ''}. {tr('A széf letöltése folyamatban…', 'Downloading the vault…')}</p>
      {:else}
        <p class="muted">{tr('A böngészőben megnyílik a Google-bejelentkezés. Engedélyezd a Drive-hozzáférést is: a program csak a saját rejtett mappáját látja.', 'The Google sign-in opens in your browser. Allow access to Drive as well: the app can only see its own hidden folder.')}</p>
        <button class="btn primary" onclick={google} disabled={busy}>{busy ? tr('Várakozás a bejelentkezésre…', 'Waiting for sign-in…') : tr('Bejelentkezés Google-lel', 'Sign in with Google')}</button>
      {/if}
      {#if error}<div class="error" role="alert">{error}</div>{/if}
      <div class="actions"><button class="btn" onclick={toChoice}>{tr('Vissza', 'Back')}</button></div>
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
    border-color: var(--accent-line);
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
