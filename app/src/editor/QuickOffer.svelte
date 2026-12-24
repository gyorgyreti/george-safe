<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { api, errText, isCancelled } from '../lib/api';
  import { onBack } from '../lib/back';
  import { declineQuickOffer } from '../lib/quick-offer';

  // Right after the master password was typed, so it does not have to be typed again to turn quick unlock on.
  let { password, method, onClose }: { password: string; method: string; onClose: () => void } = $props();

  let busy = $state(false);
  let error = $state('');
  let dialog: HTMLDialogElement;

  const title = $derived(
    method === 'Windows Hello'
      ? tr('Legközelebb Windows Hellóval oldod fel?', 'Unlock with Windows Hello next time?')
      : method === 'Touch ID'
        ? tr('Legközelebb Touch ID-val oldod fel?', 'Unlock with Touch ID next time?')
        : tr('Legközelebb ujjlenyomattal oldod fel?', 'Unlock with your fingerprint next time?'),
  );

  onMount(() => dialog.showModal());
  onBack(() => {
    if (!busy) onClose();
    return true;
  });

  async function turnOn() {
    busy = true;
    error = '';
    try {
      await api.quickEnable(password);
      onClose();
    } catch (e) {
      const t = errText(e);
      if (!isCancelled(t)) error = t;
    } finally {
      busy = false;
    }
  }

  function notNow() {
    declineQuickOffer();
    onClose();
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="quick-offer"
  oncancel={(e) => {
    e.preventDefault();
    if (!busy) onClose();
  }}
>
  <h2 id="quick-offer">{title}</h2>
  <p class="muted">{tr('Ezen az eszközön nem kell mindig beírnod a mesterjelszót, csak időnként, hogy el ne felejtsd. Később a Beállítások › Biztonság alatt be- és kikapcsolhatod.', 'You won\'t have to type the master password on this device every time, only now and then, so that you don\'t forget it. You can turn this on and off later under Settings › Security.')}</p>
  {#if error}<div class="error" role="alert">{error}</div>{/if}
  <div class="btns">
    <button class="btn" onclick={notNow} disabled={busy}>{tr('Most nem', 'Not now')}</button>
    <button class="btn primary" onclick={turnOn} disabled={busy}>{busy ? tr('Várakozás…', 'Waiting…') : tr('Bekapcsolás', 'Turn on')}</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(420px, calc(100vw - 32px));
    margin: auto;
    padding: 24px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.45);
  }
  h2 {
    margin: 0 0 10px;
    font-size: 18px;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .error {
    margin-top: 12px;
  }
  .btns {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 20px;
  }
</style>
