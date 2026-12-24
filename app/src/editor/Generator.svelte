<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { api, errText, type GeneratorSettings } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { onUse, saveDefaults = false }: { onUse?: (pw: string) => void; saveDefaults?: boolean } = $props();

  let s = $state<GeneratorSettings>({ mode: 'chars', length: 20, lower: true, upper: true, digits: true, symbols: true, avoid_ambiguous: false, words: 5, separator: '-' });
  let pw = $state('');
  let info = $state('');
  let error = $state('');
  let copied = $state(false);
  let loaded = false;

  async function regen() {
    try {
      const r = await api.generate($state.snapshot(s));
      pw = r.password;
      info = tr(`${r.label} · kb. ${Math.round(r.bits)} bit`, `${r.label} · about ${Math.round(r.bits)} bits`);
      error = '';
    } catch (e) {
      error = errText(e);
      pw = '';
    }
  }

  onMount(async () => {
    try {
      s = (await api.getShared()).generator;
    } catch {
      /* default values */
    }
    loaded = true;
    regen();
  });

  async function changed() {
    regen();
    if (saveDefaults && loaded) {
      const sh = await api.getShared();
      await api.setShared({ ...sh, generator: $state.snapshot(s) });
    }
  }

  async function copy() {
    await api.copyText(pw);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }
</script>

<div class="gen">
  <div class="out">
    <div class="pw mono" aria-live="polite">{pw || ' '}</div>
    <button class="icon-btn" title={tr('Új jelszó', 'New password')} aria-label={tr('Új jelszó', 'New password')} onclick={regen}><Icon name="restore" /></button>
  </div>
  <div class="info">{error || info}</div>
  <div class="modes" role="radiogroup" aria-label={tr('Típus', 'Type')}>
    <label class:on={s.mode === 'chars'}><input type="radio" bind:group={s.mode} value="chars" onchange={changed} />{tr('Karakteres', 'Characters')}</label>
    <label class:on={s.mode === 'words'}><input type="radio" bind:group={s.mode} value="words" onchange={changed} />{tr('Jelmondat', 'Passphrase')}</label>
  </div>
  {#if s.mode === 'chars'}
    <label class="range">{tr('Hossz', 'Length')}: {s.length}<input type="range" min="8" max="64" bind:value={s.length} oninput={changed} /></label>
    <div class="checks">
      <label><input type="checkbox" bind:checked={s.lower} onchange={changed} />{tr('Kisbetűk (a–z)', 'Lowercase letters (a–z)')}</label>
      <label><input type="checkbox" bind:checked={s.upper} onchange={changed} />{tr('Nagybetűk (A–Z)', 'Uppercase letters (A–Z)')}</label>
      <label><input type="checkbox" bind:checked={s.digits} onchange={changed} />{tr('Számjegyek (0–9)', 'Digits (0–9)')}</label>
      <label><input type="checkbox" bind:checked={s.symbols} onchange={changed} />{tr('Speciális karakterek', 'Special characters')}</label>
      <label><input type="checkbox" bind:checked={s.avoid_ambiguous} onchange={changed} />{tr('Összetéveszthetők nélkül (Il1O0o)', 'Avoid look-alikes (Il1O0o)')}</label>
    </div>
  {:else}
    <label class="range">{tr('Szavak', 'Words')}: {s.words}<input type="range" min="3" max="10" bind:value={s.words} oninput={changed} /></label>
    <div class="checks">
      <label><input type="checkbox" bind:checked={s.digits} onchange={changed} />{tr('Egy számjegy is legyen benne', 'Include a digit')}</label>
      <label class="sep">{tr('Elválasztó', 'Separator')} <select bind:value={s.separator} onchange={changed}><option value="-">{tr('kötőjel (-)', 'hyphen (-)')}</option><option value=".">{tr('pont (.)', 'period (.)')}</option><option value="_">{tr('aláhúzás (_)', 'underscore (_)')}</option><option value=" ">{tr('szóköz', 'space')}</option></select></label>
    </div>
  {/if}
  <div class="actions">
    <button class="btn" onclick={copy} disabled={!pw}><Icon name={copied ? 'check' : 'copy'} />{copied ? tr('Másolva', 'Copied') : tr('Másolás', 'Copy')}</button>
    {#if onUse}<button class="btn primary" onclick={() => onUse?.(pw)} disabled={!pw}>{tr('Ezt használom', 'Use this')}</button>{/if}
  </div>
</div>

<style>
  .gen {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .out {
    display: flex;
    align-items: center;
    gap: 8px;
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    padding: 10px 8px 10px 14px;
    background: var(--bg);
  }
  .pw {
    flex: 1;
    font-size: 16px;
    word-break: break-all;
    min-height: 22px;
  }
  .info {
    font-size: 12.5px;
    color: var(--accent-ink);
    font-weight: 600;
  }
  .modes {
    display: flex;
    gap: 8px;
  }
  .modes label {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 8px 12px;
    border: 1px solid var(--border-strong);
    border-radius: 9px;
    cursor: pointer;
  }
  .modes label.on {
    border: 2px solid var(--accent-line);
    background: var(--accent-softer);
  }
  .range {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 13px;
    font-weight: 600;
  }
  .checks {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .checks label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .sep select {
    height: 32px;
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    background: var(--surface);
    padding: 0 8px;
  }
  .actions {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
  }
</style>
