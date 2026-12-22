<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errText, colorFor, initial, type Entry, type UrlMode } from '../lib/api';
  import Icon from '../lib/Icon.svelte';
  import Strength from './Strength.svelte';
  import Generator from './Generator.svelte';

  let { id, url = '', onSaved, onCancel }: { id: string | null; url?: string; onSaved: (id: string) => void; onCancel: () => void } = $props();

  const blank = (): Entry => ({
    id: '',
    title: '',
    username: '',
    password: '',
    urls: [''],
    totp: '',
    notes: '',
    tags: [],
    favorite: false,
    on_tab: true,
    color: '',
    custom_fields: [],
    expires: '',
    created: 0,
    modified: 0,
    password_changed: 0,
    deleted: 0,
    history: [],
    last_used: 0,
    url_modes: [],
    autofill: false,
    autologin: false,
  });

  const MODES: { v: UrlMode; label: string; hint: string }[] = [
    { v: 'domain', label: 'Domain', hint: 'A domain minden oldala, aldomainekkel (aldomainen csak kattintásra tölt ki)' },
    { v: 'url', label: 'URL', hint: 'Ez a cím; a ? és # utáni rész bármi lehet' },
    { v: 'exact', label: 'Teljes egyezés', hint: 'Pontosan ez a cím, paraméterekkel együtt' },
  ];

  function addUrl() {
    e.urls = [...e.urls, ''];
    e.url_modes = [...e.url_modes.slice(0, e.urls.length - 1), 'domain'];
  }
  function removeUrl(i: number) {
    e.urls = e.urls.filter((_, j) => j !== i);
    e.url_modes = e.url_modes.filter((_, j) => j !== i);
  }

  let e = $state<Entry>(blank());
  let tagText = $state('');
  let showPw = $state(false);
  let showGen = $state(false);
  let error = $state('');
  let busy = $state(false);
  let totpPreview = $state('');
  let titleEl: HTMLInputElement;
  // Az erősségjelző csak új (most beírt vagy generált) jelszónál látszik.
  let originalPw = $state('');

  const COLORS = ['', '#0F766E', '#1D4ED8', '#B45309', '#334155', '#B91C1C', '#4338CA', '#047857', '#6D28D9', '#BE185D'];

  onMount(async () => {
    if (!id && url) {
      e.urls = [url];
      e.url_modes = ['url'];
      e.autofill = true;
      try {
        e.title = new URL(url).hostname.replace(/^www\./, '');
      } catch {}
    }
    if (id) {
      try {
        e = await api.getForEdit(id);
        originalPw = e.password;
        if (!e.urls.length) e.urls = [''];
        e.url_modes = e.urls.map((_, i) => e.url_modes?.[i] ?? 'domain');
        tagText = e.tags.map((t) => `#${t}`).join(' ');
      } catch (err) {
        error = errText(err);
      }
    }
    titleEl?.focus();
  });

  $effect(() => {
    const t = e.totp.trim();
    if (!t) {
      totpPreview = '';
      return;
    }
    api.totpPreview(t).then(
      (c) => (totpPreview = `Jelenlegi kód: ${c.code}`),
      (err) => (totpPreview = errText(err)),
    );
  });

  async function save(ev: Event) {
    ev.preventDefault();
    error = '';
    if (!e.title.trim()) {
      error = 'A megnevezés kötelező.';
      titleEl?.focus();
      return;
    }
    busy = true;
    try {
      const entry = $state.snapshot(e) as Entry;
      entry.tags = tagText.split(/[\s,]+/).map((t) => t.replace(/^#/, '')).filter(Boolean);
      const newId = await api.save(entry);
      e.password = '';
      onSaved(newId);
    } catch (err) {
      error = errText(err);
    } finally {
      busy = false;
    }
  }

  function addField(hidden: boolean) {
    e.custom_fields = [...e.custom_fields, { name: '', value: '', hidden }];
  }
</script>

<form class="form" onsubmit={save}>
  <div class="head">
    <div class="avatar" style="width:48px;height:48px;font-size:20px;border-radius:12px;background:{colorFor(e.title || '?', e.color)}">{initial(e.title || '?')}</div>
    <h1>{id ? 'Bejegyzés szerkesztése' : 'Új bejegyzés'}</h1>
  </div>

  <label class="field"><span>Megnevezés</span><input bind:this={titleEl} bind:value={e.title} placeholder="pl. GitLab" /></label>
  <label class="field"><span>Felhasználónév</span><input bind:value={e.username} autocomplete="off" spellcheck="false" /></label>

  <div class="field">
    <span>Jelszó</span>
    <div class="pwrow">
      <input class="mono" type={showPw ? 'text' : 'password'} bind:value={e.password} autocomplete="new-password" spellcheck="false" aria-label="Jelszó" />
      <button type="button" class="btn" onclick={() => (showPw = !showPw)}><Icon name={showPw ? 'eye-off' : 'eye'} />{showPw ? 'Elrejt' : 'Mutat'}</button>
      <button type="button" class="btn" onclick={() => (showGen = !showGen)}><Icon name="dice" />Generálás</button>
    </div>
    {#if e.password !== originalPw}<Strength password={e.password} />{/if}
    {#if showGen}
      <div class="gen">
        <Generator
          onUse={(pw) => {
            e.password = pw;
            showGen = false;
            showPw = true;
          }}
        />
      </div>
    {/if}
  </div>

  <div class="field">
    <span>Webcím</span>
    {#each e.urls as _, i}
      <div class="pwrow">
        <input bind:value={e.urls[i]} placeholder="https://" spellcheck="false" aria-label="Webcím {i + 1}" />
        <select class="mode" bind:value={e.url_modes[i]} aria-label="Egyezési mód {i + 1}" title={MODES.find((m) => m.v === (e.url_modes[i] ?? 'domain'))?.hint}>
          {#each MODES as m}<option value={m.v}>{m.label}</option>{/each}
        </select>
        {#if e.urls.length > 1}<button type="button" class="icon-btn" aria-label="Webcím törlése" onclick={() => removeUrl(i)}><Icon name="x" /></button>{/if}
      </div>
    {/each}
    <button type="button" class="linkbtn" onclick={addUrl}>+ További webcím</button>
    <small class="muted">{MODES.find((m) => m.v === (e.url_modes[0] ?? 'domain'))?.hint}</small>
  </div>

  <div class="checks">
    <label title="A Chrome-bővítmény az illeszkedő oldalon betöltéskor kitölti a mezőket"><input type="checkbox" bind:checked={e.autofill} onchange={() => { if (!e.autofill) e.autologin = false; }} />Automatikus kitöltés a böngészőben</label>
    <label title="Kitöltés után el is küldi az űrlapot (például Entert nyom)" class:dim={!e.autofill}><input type="checkbox" bind:checked={e.autologin} disabled={!e.autofill} />Automatikus belépés</label>
  </div>

  <label class="field">
    <span>2FA-kulcs (TOTP)</span>
    <input class="mono" bind:value={e.totp} placeholder="base32 kulcs vagy otpauth://… cím" spellcheck="false" />
    {#if totpPreview}<small class="muted">{totpPreview}</small>{/if}
  </label>

  <label class="field"><span>Megjegyzés</span><textarea rows="4" bind:value={e.notes}></textarea></label>

  <div class="field">
    <span>Egyedi mezők</span>
    {#each e.custom_fields as f, i}
      <div class="pwrow">
        <input bind:value={f.name} placeholder="Név" aria-label="Mező neve" style="max-width:180px" />
        <input class:mono={f.hidden} type={f.hidden ? 'password' : 'text'} bind:value={f.value} placeholder="Érték" aria-label="Mező értéke" />
        <label class="inline"><input type="checkbox" bind:checked={f.hidden} />Rejtett</label>
        <button type="button" class="icon-btn" aria-label="Mező törlése" onclick={() => (e.custom_fields = e.custom_fields.filter((_, j) => j !== i))}><Icon name="x" /></button>
      </div>
    {/each}
    <div class="row-btns">
      <button type="button" class="linkbtn" onclick={() => addField(false)}>+ Szöveges mező</button>
      <button type="button" class="linkbtn" onclick={() => addField(true)}>+ Rejtett mező (pl. PIN)</button>
    </div>
  </div>

  <div class="grid2">
    <label class="field"><span>Címkék</span><input bind:value={tagText} placeholder="#fejlesztés #pénzügy" spellcheck="false" /></label>
    <label class="field"><span>Lejárati dátum</span><input type="date" bind:value={e.expires} /></label>
  </div>

  <div class="field">
    <span>Szín</span>
    <div class="colors">
      {#each COLORS as c}
        <button type="button" class="sw" class:on={e.color === c} style="background:{c || colorFor(e.title || '?')}" aria-label={c ? `Szín ${c}` : 'Automatikus szín'} title={c ? c : 'Automatikus'} onclick={() => (e.color = c)}>{c ? '' : 'A'}</button>
      {/each}
    </div>
  </div>

  <div class="checks">
    <label><input type="checkbox" bind:checked={e.on_tab} />A fülön látszik</label>
    <label><input type="checkbox" bind:checked={e.favorite} />Kedvenc</label>
  </div>

  {#if error}<div class="error" role="alert">{error}</div>{/if}
  <div class="actions">
    <button type="button" class="btn" onclick={onCancel}>Mégse</button>
    <button type="submit" class="btn primary" disabled={busy}>{busy ? 'Mentés…' : 'Mentés'}</button>
  </div>
</form>

<style>
  .mode {
    flex: none;
    width: 150px;
  }
  .dim {
    opacity: 0.55;
  }
  .form {
    padding: 28px 36px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 760px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  h1 {
    margin: 0;
    font-size: 22px;
  }
  .pwrow {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .pwrow input {
    flex: 1;
    min-width: 0;
    height: 38px;
    padding: 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: 9px;
    background: var(--surface);
  }
  .gen {
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 16px;
    background: var(--surface);
    margin-top: 4px;
  }
  .linkbtn {
    border: 0;
    background: none;
    color: var(--accent-ink);
    padding: 2px 0;
    align-self: flex-start;
    font-size: 13px;
  }
  .row-btns {
    display: flex;
    gap: 16px;
  }
  .inline {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 13px;
    font-weight: 400 !important;
    white-space: nowrap;
  }
  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }
  .colors {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .sw {
    width: 30px;
    height: 30px;
    border-radius: 15px;
    border: 2px solid transparent;
    color: #fff;
    font-size: 11px;
    font-weight: 700;
  }
  .sw.on {
    outline: 2px solid var(--accent-line);
    outline-offset: 2px;
  }
  .checks {
    display: flex;
    gap: 20px;
  }
  .checks label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    position: sticky;
    bottom: 0;
    background: var(--surface);
    padding: 12px 0;
    border-top: 1px solid var(--border);
  }
  @media (max-width: 760px) {
    .form {
      padding: 18px 16px 32px;
    }
    .mode {
      width: 110px;
    }
  }
</style>
