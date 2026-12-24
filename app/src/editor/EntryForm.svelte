<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { api, errText, colorFor, initial, fileInfo, fmtSize, type Entry, type Kind, type UrlMode } from '../lib/api';
  import { onBack } from '../lib/back';
  import Icon from '../lib/Icon.svelte';
  import Strength from './Strength.svelte';
  import Generator from './Generator.svelte';

  let { id, url = '', newKind = '', onSaved, onCancel }: { id: string | null; url?: string; newKind?: Kind; onSaved: (id: string) => void; onCancel: () => void } = $props();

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
    kind: '',
  });

  const MODES: { v: UrlMode; label: string; hint: string }[] = [
    { v: 'domain', label: 'Domain', hint: tr('A domain minden oldala, aldomainekkel (aldomainen csak kattintásra tölt ki)', 'Every page of the domain, including subdomains (on subdomains it fills in only when you click)') },
    { v: 'url', label: 'URL', hint: tr('Ez a cím; a ? és # utáni rész bármi lehet', 'This address; anything may follow after ? and #') },
    { v: 'exact', label: tr('Teljes egyezés', 'Exact match'), hint: tr('Pontosan ez a cím, paraméterekkel együtt', 'Exactly this address, including parameters') },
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
  // The strength meter is shown only for a new password (just typed or generated).
  let originalPw = $state('');

  const written = () => JSON.stringify([e, tagText]);
  let opened = ''; // what was in the form when it opened

  // Back closes the generator first; what was written here is thrown away only if the user says so.
  onBack(() => {
    if (showGen) showGen = false;
    else if (opened && written() !== opened) leave();
    else return false;
    return true;
  });
  async function leave() {
    const { ask } = await import('@tauri-apps/plugin-dialog');
    const ok = await ask(tr('Amit itt módosítottál, még nincs elmentve.', 'Your changes here are not saved yet.'), {
      title: tr('Elveted a módosításokat?', 'Discard changes?'),
      kind: 'warning',
      okLabel: tr('Elvetés', 'Discard'),
      cancelLabel: tr('Szerkesztés folytatása', 'Keep editing'),
    });
    if (ok) onCancel();
  }

  const COLORS = ['', '#0F766E', '#1D4ED8', '#B45309', '#334155', '#B91C1C', '#4338CA', '#047857', '#6D28D9', '#BE185D'];

  onMount(async () => {
    if (!id && !url) setKind(newKind);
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
    opened = written();
    titleEl?.focus();
  });

  $effect(() => {
    const t = e.totp.trim();
    if (!t) {
      totpPreview = '';
      return;
    }
    api.totpPreview(t).then(
      (c) => (totpPreview = tr(`Jelenlegi kód: ${c.code}`, `Current code: ${c.code}`)),
      (err) => (totpPreview = errText(err)),
    );
  });

  async function save(ev: Event) {
    ev.preventDefault();
    error = '';
    if (!e.title.trim()) {
      error = tr('A megnevezés kötelező.', 'A name is required.');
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

  const keys = $derived(e.kind === 'keys');
  // Which key's value is shown while editing (by its number); the new, empty row's always is.
  let shownKeys = $state<boolean[]>([]);

  // Only for a new entry: the shared fields already filled in (title, notes, tags) are kept.
  function setKind(kind: Kind) {
    if (e.kind === kind) return;
    e.kind = kind;
    e.on_tab = kind !== 'keys';
    e.custom_fields = [];
    shownKeys = [];
    if (kind === 'keys') addKey();
  }
  function addKey() {
    e.custom_fields = [...e.custom_fields, { name: '', value: '', hidden: true }];
    shownKeys[e.custom_fields.length - 1] = true;
  }
  function removeKey(i: number) {
    e.custom_fields = e.custom_fields.filter((_, j) => j !== i);
    shownKeys = shownKeys.filter((_, j) => j !== i);
  }
  async function pickFile(i: number) {
    error = '';
    try {
      const value = await api.keyFilePick();
      if (!value) return;
      e.custom_fields[i].value = value;
      if (!e.custom_fields[i].name.trim()) e.custom_fields[i].name = fileInfo(value)?.name ?? '';
    } catch (err) {
      error = errText(err);
    }
  }

  function addField(hidden: boolean) {
    e.custom_fields = [...e.custom_fields, { name: '', value: '', hidden }];
  }
</script>

<form class="form" onsubmit={save}>
  <div class="head">
    <div class="avatar" style="width:48px;height:48px;font-size:20px;border-radius:12px;background:{colorFor(e.title || '?', e.color)}">{initial(e.title || '?')}</div>
    <h1>{id ? tr('Bejegyzés szerkesztése', 'Edit entry') : tr('Új bejegyzés', 'New entry')}</h1>
  </div>

  {#if !id}
    <div class="kinds" role="radiogroup" aria-label={tr('Típus', 'Type')}>
      <button type="button" class="btn" class:on={!keys} role="radio" aria-checked={!keys} onclick={() => setKind('')}><Icon name="lock" />{tr('Jelszó', 'Password')}</button>
      <button type="button" class="btn" class:on={keys} role="radio" aria-checked={keys} onclick={() => setKind('keys')}><Icon name="key" />{tr('Kulcsok', 'Keys')}</button>
    </div>
  {/if}

  <label class="field"><span>{tr('Megnevezés', 'Name')}</span><input bind:this={titleEl} bind:value={e.title} placeholder={keys ? tr('pl. Android-aláírás', 'e.g. Android signing') : tr('pl. GitLab', 'e.g. GitLab')} /></label>

  {#if keys}
    <div class="field">
      <span>{tr('Kulcsok és értékek', 'Keys and values')}</span>
      {#each e.custom_fields as f, i}
        {@const file = fileInfo(f.value)}
        <div class="key">
          <div class="pwrow">
            <input class="mono" bind:value={f.name} placeholder={tr('Név, pl. SIGNING_KEY', 'Name, e.g. SIGNING_KEY')} aria-label={tr(`${i + 1}. kulcs neve`, `Name of key ${i + 1}`)} autocomplete="off" autocapitalize="off" spellcheck="false" />
            {#if !file}<button type="button" class="icon-btn" title={shownKeys[i] ? tr('Elrejt', 'Hide') : tr('Mutat', 'Show')} aria-label={shownKeys[i] ? tr('Érték elrejtése', 'Hide value') : tr('Érték mutatása', 'Show value')} onclick={() => (shownKeys[i] = !shownKeys[i])}><Icon name={shownKeys[i] ? 'eye-off' : 'eye'} /></button>{/if}
            <button type="button" class="icon-btn" title={tr('Kulcs törlése', 'Delete key')} aria-label={tr(`${i + 1}. kulcs törlése`, `Delete key ${i + 1}`)} onclick={() => removeKey(i)}><Icon name="x" /></button>
          </div>
          {#if file}
            <div class="file"><span class="fname">{file.name}</span><span class="muted">{fmtSize(file.size)}</span><button type="button" class="linkbtn" onclick={() => pickFile(i)}>{tr('Másik fájl', 'Another file')}</button><button type="button" class="linkbtn" onclick={() => { f.value = ''; shownKeys[i] = true; }}>{tr('Szöveg helyette', 'Use text instead')}</button></div>
          {:else}
            <textarea class="mono" class:masked={!shownKeys[i]} rows={Math.min(8, Math.max(2, f.value.split('\n').length))} bind:value={f.value} placeholder={tr('Érték (több sor is lehet)', 'Value (can have several lines)')} aria-label={tr(`${i + 1}. kulcs értéke`, `Value of key ${i + 1}`)} autocomplete="off" autocapitalize="off" spellcheck="false"></textarea>
            {#if !f.value}<button type="button" class="linkbtn" onclick={() => pickFile(i)}>{tr('Fájl betöltése…', 'Load a file…')}</button>{/if}
          {/if}
        </div>
      {/each}
      <button type="button" class="linkbtn" onclick={addKey}>{tr('+ További kulcs', '+ Another key')}</button>
      <small class="muted">{tr('Egy szöveg legfeljebb 64 KB, egy fájl legfeljebb 256 KB lehet.', 'A text can be up to 64 KB, a file up to 256 KB.')}</small>
    </div>
  {:else}
  <label class="field"><span>{tr('Felhasználónév', 'Username')}</span><input bind:value={e.username} autocomplete="off" spellcheck="false" /></label>

  <div class="field">
    <span>{tr('Jelszó', 'Password')}</span>
    <div class="pwrow">
      <input class="mono" type={showPw ? 'text' : 'password'} bind:value={e.password} autocomplete="new-password" spellcheck="false" aria-label={tr('Jelszó', 'Password')} />
      <button type="button" class="btn" onclick={() => (showPw = !showPw)}><Icon name={showPw ? 'eye-off' : 'eye'} />{showPw ? tr('Elrejt', 'Hide') : tr('Mutat', 'Show')}</button>
      <button type="button" class="btn" onclick={() => (showGen = !showGen)}><Icon name="dice" />{tr('Generálás', 'Generate')}</button>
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
    <span>{tr('Webcím', 'Web address')}</span>
    {#each e.urls as _, i}
      <div class="pwrow">
        <input bind:value={e.urls[i]} placeholder="https://" spellcheck="false" aria-label={tr(`Webcím ${i + 1}`, `Web address ${i + 1}`)} />
        <select class="mode" bind:value={e.url_modes[i]} aria-label={tr(`Egyezési mód ${i + 1}`, `Match mode ${i + 1}`)} title={MODES.find((m) => m.v === (e.url_modes[i] ?? 'domain'))?.hint}>
          {#each MODES as m}<option value={m.v}>{m.label}</option>{/each}
        </select>
        {#if e.urls.length > 1}<button type="button" class="icon-btn" aria-label={tr('Webcím törlése', 'Delete web address')} onclick={() => removeUrl(i)}><Icon name="x" /></button>{/if}
      </div>
    {/each}
    <button type="button" class="linkbtn" onclick={addUrl}>{tr('+ További webcím', '+ Another web address')}</button>
    <small class="muted">{MODES.find((m) => m.v === (e.url_modes[0] ?? 'domain'))?.hint}</small>
  </div>

  <div class="checks">
    <label title={tr('A Chrome-bővítmény az illeszkedő oldalon betöltéskor kitölti a mezőket', 'The Chrome extension fills in the fields when a matching page loads')}><input type="checkbox" bind:checked={e.autofill} onchange={() => { if (!e.autofill) e.autologin = false; }} />{tr('Automatikus kitöltés a böngészőben', 'Fill in automatically in the browser')}</label>
    <label title={tr('Kitöltés után el is küldi az űrlapot (például Entert nyom)', 'Also submits the form after filling it in (as if you pressed Enter)')} class:dim={!e.autofill}><input type="checkbox" bind:checked={e.autologin} disabled={!e.autofill} />{tr('Automatikus belépés', 'Sign in automatically')}</label>
  </div>

  <label class="field">
    <span>{tr('2FA-kulcs (TOTP)', '2FA key (TOTP)')}</span>
    <input class="mono" bind:value={e.totp} placeholder={tr('base32 kulcs vagy otpauth://… cím', 'base32 key or otpauth://… address')} spellcheck="false" />
    {#if totpPreview}<small class="muted">{totpPreview}</small>{/if}
  </label>

  {/if}

  <label class="field"><span>{tr('Megjegyzés', 'Notes')}</span><textarea rows="4" bind:value={e.notes}></textarea></label>

  {#if !keys}
  <div class="field">
    <span>{tr('Egyedi mezők', 'Custom fields')}</span>
    {#each e.custom_fields as f, i}
      <div class="pwrow">
        <input bind:value={f.name} placeholder={tr('Név', 'Name')} aria-label={tr('Mező neve', 'Field name')} style="max-width:180px" />
        <input class:mono={f.hidden} type={f.hidden ? 'password' : 'text'} bind:value={f.value} placeholder={tr('Érték', 'Value')} aria-label={tr('Mező értéke', 'Field value')} />
        <label class="inline"><input type="checkbox" bind:checked={f.hidden} />{tr('Rejtett', 'Hidden')}</label>
        <button type="button" class="icon-btn" aria-label={tr('Mező törlése', 'Delete field')} onclick={() => (e.custom_fields = e.custom_fields.filter((_, j) => j !== i))}><Icon name="x" /></button>
      </div>
    {/each}
    <div class="row-btns">
      <button type="button" class="linkbtn" onclick={() => addField(false)}>{tr('+ Szöveges mező', '+ Text field')}</button>
      <button type="button" class="linkbtn" onclick={() => addField(true)}>{tr('+ Rejtett mező (pl. PIN)', '+ Hidden field (e.g. PIN)')}</button>
    </div>
  </div>
  {/if}

  <div class="grid2">
    <label class="field"><span>{tr('Címkék', 'Tags')}</span><input bind:value={tagText} placeholder={tr('#fejlesztés #pénzügy', '#work #finance')} spellcheck="false" /></label>
    <label class="field"><span>{tr('Lejárati dátum', 'Expiry date')}</span><input type="date" bind:value={e.expires} /></label>
  </div>

  <div class="field">
    <span>{tr('Szín', 'Color')}</span>
    <div class="colors">
      {#each COLORS as c}
        <button type="button" class="sw" class:on={e.color === c} style="background:{c || colorFor(e.title || '?')}" aria-label={c ? tr(`Szín ${c}`, `Color ${c}`) : tr('Automatikus szín', 'Automatic color')} title={c ? c : tr('Automatikus', 'Automatic')} onclick={() => (e.color = c)}>{c ? '' : 'A'}</button>
      {/each}
    </div>
  </div>

  <div class="checks">
    {#if !keys}<label><input type="checkbox" bind:checked={e.on_tab} />{tr('A fülön látszik', 'Shown on the tab')}</label>{/if}
    <label><input type="checkbox" bind:checked={e.favorite} />{tr('Kedvenc', 'Favorite')}</label>
  </div>

  {#if error}<div class="error" role="alert">{error}</div>{/if}
  <div class="actions">
    <button type="button" class="btn" onclick={onCancel}>{tr('Mégse', 'Cancel')}</button>
    <button type="submit" class="btn primary" disabled={busy}>{busy ? tr('Mentés…', 'Saving…') : tr('Mentés', 'Save')}</button>
  </div>
</form>

<style>
  .kinds {
    display: flex;
    gap: 8px;
  }
  .kinds .on {
    border-color: var(--accent-line);
    color: var(--accent-ink);
    font-weight: 600;
  }
  .key {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 12px;
    margin-bottom: 4px;
  }
  .key textarea {
    font-size: 13px;
    word-break: break-all;
  }
  .masked {
    -webkit-text-security: disc;
  }
  .file {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 14px;
    font-size: 13px;
  }
  .fname {
    word-break: break-all;
  }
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
