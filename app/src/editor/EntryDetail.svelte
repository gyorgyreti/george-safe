<script lang="ts">
  import { tr } from '../lib/i18n';
  import { afterSecretCopy } from '../lib/bubble';
  import { onMount } from 'svelte';
  import { api, errText, colorFor, initial, fmtDate, fmtSize, type Detail, type DetailField, type TotpCode } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { id, onEdit, onGone }: { id: string; onEdit: () => void; onGone: () => void } = $props();

  let d = $state<Detail | null>(null);
  let error = $state('');
  let shown = $state<Record<string, string>>({});
  let flash = $state<string | null>(null);
  let code = $state<TotpCode | null>(null);
  let timer: ReturnType<typeof setInterval> | undefined;
  let flashTimer: ReturnType<typeof setTimeout> | undefined;

  async function load() {
    try {
      d = await api.get(id);
      error = '';
      if (d.has_totp) tick();
    } catch (e) {
      error = errText(e);
    }
  }

  async function tick() {
    try {
      code = await api.totp(id);
    } catch {
      code = null;
    }
  }

  onMount(() => {
    load();
    timer = setInterval(() => d?.has_totp && tick(), 1000);
    return () => {
      clearInterval(timer);
      shown = {};
    };
  });

  async function copy(field: string) {
    try {
      await api.copy(id, field);
      if (field === 'password' || field === 'totp') afterSecretCopy();
      flash = field;
      clearTimeout(flashTimer);
      flashTimer = setTimeout(() => (flash = null), 2000);
    } catch (e) {
      error = errText(e);
    }
  }

  async function toggle(field: string) {
    if (shown[field] !== undefined) {
      const { [field]: _, ...rest } = shown;
      shown = rest;
    } else {
      shown = { ...shown, [field]: await api.reveal(id, field) };
    }
  }

  async function saveFile(field: string) {
    try {
      if (await api.keyFileSave(id, field)) {
        flash = `file:${field}`;
        clearTimeout(flashTimer);
        flashTimer = setTimeout(() => (flash = null), 2000);
      }
    } catch (e) {
      error = errText(e);
    }
  }

  async function flag(f: 'favorite' | 'on_tab') {
    if (!d) return;
    await api.setFlag(id, f, !d[f]);
  }

  async function remove() {
    if (!d) return;
    const { ask } = await import('@tauri-apps/plugin-dialog');
    const ok = await ask(tr(`Biztosan törlöd ezt a bejegyzést: „${d.title}”?\n\nA törlés végleges, nem vonható vissza, és minden szinkronizált gépedről eltűnik.`, `Delete the entry “${d.title}”?\n\nThis is permanent, can't be undone, and removes it from all your synced devices.`), {
      title: tr('Bejegyzés törlése', 'Delete entry'),
      kind: 'warning',
      okLabel: tr('Végleges törlés', 'Delete permanently'),
      cancelLabel: tr('Mégse', 'Cancel'),
    });
    if (!ok) return;
    try {
      await api.action(id, 'purge');
      onGone();
    } catch (e) {
      error = errText(e);
    }
  }
</script>

{#snippet keyRow(f: DetailField, field: string, when: number)}
  <div class="f keyrow" class:open={shown[field] !== undefined}>
    <div class="l"><div class="knrow"><span class="mono kn">{f.name || tr('Mező', 'Field')}</span>{#if f.name}<button class="icon-btn" title={flash === `name:${field}` ? tr('Név másolva', 'Name copied') : tr('Név másolása', 'Copy name')} aria-label={tr(`Név másolása: ${f.name}`, `Copy name: ${f.name}`)} onclick={() => copy(`name:${field}`)}><Icon name={flash === `name:${field}` ? 'check' : 'copy'} size={14} /></button>{/if}</div>{#if when}{fmtDate(when)}{/if}</div>
    <div class="v">
      {#if f.file}<div class="small">{f.file} <span class="muted" style="white-space: nowrap">{fmtSize(f.size)}</span></div>{/if}
      {#if shown[field] !== undefined}<pre class="mono selectable">{shown[field]}</pre>{:else if !f.file}<span class="mono">••••••••</span>{/if}
    </div>
    <div class="b">
      <button class="btn small" onclick={() => toggle(field)}>{shown[field] !== undefined ? tr('Elrejt', 'Hide') : tr('Mutat', 'Show')}</button>
      <button class="btn small" title={tr('Mentés fájlba, titkosítatlanul', 'Save to a file, unencrypted')} onclick={() => saveFile(field)}>{flash === `file:${field}` ? tr('Mentve', 'Saved') : tr('Fájlba…', 'To file…')}</button>
      <button class="btn small primary" title={tr('Érték másolása', 'Copy value')} onclick={() => copy(field)}>{flash === field ? tr('Másolva', 'Copied') : tr('Másolás', 'Copy')}</button>
    </div>
  </div>
{/snippet}

{#if error}
  <div class="pad error">{error}</div>
{/if}
{#if d}
  <div class="detail">
    <div class="head">
      <div class="avatar" style="width:48px;height:48px;font-size:20px;border-radius:12px;background:{colorFor(d.title, d.color)}">{initial(d.title)}</div>
      <div class="ht">
        <h1>{d.title}</h1>
        <div class="muted small">{tr('Módosítva', 'Changed')} {fmtDate(d.modified)}</div>
      </div>
      <button class="icon-btn" class:fav={d.favorite} title={d.favorite ? tr('Kivétel a kedvencek közül', 'Remove from favorites') : tr('Kedvenc', 'Favorite')} aria-label={tr('Kedvenc', 'Favorite')} aria-pressed={d.favorite} onclick={() => flag('favorite')}><Icon name="star" fill={d.favorite} /></button>
      <button class="btn" onclick={onEdit}><Icon name="edit" />{tr('Szerkesztés', 'Edit')}</button>
      <button class="icon-btn" title={tr('Törlés', 'Delete')} aria-label={tr('Törlés', 'Delete')} onclick={remove}><Icon name="trash" /></button>
    </div>

    <div class="chips">
      {#if d.kind === 'keys'}<span class="chip">{tr('Kulcsok', 'Keys')}</span>{:else}<button class="chip" class:accent={d.on_tab} onclick={() => flag('on_tab')} title={tr('Kattints a módosításhoz', 'Click to change')}>{d.on_tab ? tr('A fülön látszik', 'Shown on the tab') : tr('Nincs a fülön', 'Not on the tab')}</button>{/if}
      {#each d.tags as t}<span class="chip">#{t}</span>{/each}
      {#if d.expires}<span class="chip">{tr('Lejár', 'Expires')}: {d.expires}</span>{/if}
    </div>

    <div class="fields">
      {#if d.username}
        <div class="f">
          <div class="l">{tr('Felhasználónév', 'Username')}</div>
          <div class="v">{d.username}</div>
          <div class="b"><button class="btn small" onclick={() => copy('username')}>{flash === 'username' ? tr('Másolva', 'Copied') : tr('Másolás', 'Copy')}</button></div>
        </div>
      {/if}
      {#if d.password_len}
        <div class="f">
          <div class="l">{tr('Jelszó', 'Password')}</div>
          <div class="v">
            <div class="mono pw">{shown.password ?? '•'.repeat(Math.min(d.password_len, 24))}</div>
          </div>
          <div class="b">
            <button class="btn small" onclick={() => toggle('password')}>{shown.password !== undefined ? tr('Elrejt', 'Hide') : tr('Mutat', 'Show')}</button>
            <button class="btn small primary" onclick={() => copy('password')}>{flash === 'password' ? tr('Másolva', 'Copied') : tr('Másolás', 'Copy')}</button>
          </div>
        </div>
      {/if}
      {#if d.has_totp}
        <div class="f">
          <div class="l">{tr('2FA-kód', '2FA code')}</div>
          <div class="v totp">
            {#if code}<span class="mono code">{code.code.replace(/^(\d{3})(\d+)$/, '$1 $2')}</span><span class="muted small">{tr(`még ${code.remaining} mp`, `${code.remaining} s left`)}</span>{:else}<span class="error">{tr('Hibás 2FA-kulcs', 'Invalid 2FA key')}</span>{/if}
          </div>
          <div class="b"><button class="btn small" onclick={() => copy('totp')}>{flash === 'totp' ? tr('Másolva', 'Copied') : tr('Másolás', 'Copy')}</button></div>
        </div>
      {/if}
      {#each d.urls as u, i}
        <div class="f">
          <div class="l">{i === 0 ? tr('Webcím', 'Web address') : ''}</div>
          <div class="v url">{u}</div>
          <div class="b">
            {#if i === 0}<button class="btn small" onclick={() => api.openUrl(id)}>{tr('Megnyitás', 'Open')}</button>{/if}
          </div>
        </div>
      {/each}
      {#each d.custom_fields as cf, i}
        {#if d.kind === 'keys'}
          {@render keyRow(cf, `custom:${i}`, 0)}
        {:else}
        <div class="f">
          <div class="l">{cf.name || tr('Mező', 'Field')}</div>
          <div class="v" class:mono={cf.hidden}>{cf.hidden ? (shown[`custom:${i}`] ?? '••••••••') : cf.value}</div>
          <div class="b">
            {#if cf.hidden}<button class="btn small" onclick={() => toggle(`custom:${i}`)}>{shown[`custom:${i}`] !== undefined ? tr('Elrejt', 'Hide') : tr('Mutat', 'Show')}</button>{/if}
            <button class="btn small" onclick={() => copy(`custom:${i}`)}>{flash === `custom:${i}` ? tr('Másolva', 'Copied') : tr('Másolás', 'Copy')}</button>
          </div>
        </div>
        {/if}
      {/each}
      {#if d.notes}
        <div class="f">
          <div class="l">{tr('Megjegyzés', 'Notes')}</div>
          <div class="v notes">{d.notes}</div>
          <div class="b"></div>
        </div>
      {/if}
    </div>

    {#if d.history.length}
      <div class="hist">
        <h2>{tr('Jelszóelőzmények', 'Password history')}</h2>
        {#each d.history as when, i}
          <div class="hrow">
            <span class="muted">{fmtDate(when)} – {tr('előző jelszó', 'previous password')}</span>
            <span class="mono">{shown[`history:${i}`] ?? '••••••••'}</span>
            <button class="btn small" onclick={() => toggle(`history:${i}`)}>{shown[`history:${i}`] !== undefined ? tr('Elrejt', 'Hide') : tr('Mutat', 'Show')}</button>
            <button class="btn small" onclick={() => copy(`history:${i}`)}>{flash === `history:${i}` ? tr('Másolva', 'Copied') : tr('Másolás', 'Copy')}</button>
          </div>
        {/each}
      </div>
    {/if}
    {#if d.field_history.length}
      <div class="hist">
        <h2>{tr('Korábbi értékek', 'Previous values')}</h2>
        <div class="fields">
          {#each d.field_history as h, i}{@render keyRow(h.field, `fhistory:${i}`, h.replaced)}{/each}
        </div>
      </div>
    {/if}
    <div class="meta muted small">{tr('Létrehozva', 'Created')} {fmtDate(d.created)}{#if d.kind !== 'keys'} · {tr('jelszó utoljára módosítva', 'password last changed')} {fmtDate(d.password_changed)}{/if}</div>
  </div>
{/if}

<style>
  .pad {
    padding: 16px 32px;
  }
  .detail {
    padding: 28px 36px;
    display: flex;
    flex-direction: column;
    gap: 18px;
    max-width: 900px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .ht {
    flex: 1;
    min-width: 200px;
  }
  h1 {
    margin: 0;
    font-size: 22px;
    word-break: break-word;
  }
  .small {
    font-size: 12.5px;
  }
  .fav {
    color: #b45309;
  }
  .chips {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .chips button.chip {
    border: 0;
  }
  .fields {
    border: 1px solid var(--border);
    border-radius: 12px;
    overflow: hidden;
  }
  .f {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
  }
  .f:last-child {
    border-bottom: 0;
  }
  .l {
    font-size: 13px;
    color: var(--muted);
  }
  .v {
    word-break: break-word;
  }
  .b {
    display: flex;
    gap: 6px;
  }
  .pw {
    font-size: 15px;
    letter-spacing: 0.06em;
  }
  .totp {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .code {
    font-size: 18px;
    font-weight: 600;
  }
  .url {
    color: var(--accent-ink);
  }
  .knrow {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .knrow .icon-btn {
    flex: none;
  }
  .kn {
    word-break: break-all;
    color: var(--text);
  }
  /* The value shown gets the full width, below the row. */
  .keyrow.open .v {
    grid-column: 1 / -1;
    order: 1;
  }
  .keyrow.open .l {
    grid-column: 1 / 3;
  }
  pre {
    margin: 0;
    font-size: 12.5px;
    white-space: pre-wrap;
    word-break: break-all;
    max-height: 260px;
    overflow: auto;
  }
  .notes {
    white-space: pre-wrap;
    line-height: 1.5;
  }
  .hist h2 {
    font-size: 14px;
    margin: 0 0 8px;
  }
  .hrow {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    padding: 4px 0;
  }
  .hrow .mono {
    flex: 1;
  }
  @media (max-width: 760px) {
    .detail {
      padding: 18px 16px 32px;
    }
    .f {
      grid-template-columns: minmax(0, 1fr) auto;
      row-gap: 4px;
    }
    .l,
    .keyrow.open .l,
    .keyrow .v {
      grid-column: 1 / -1;
    }
  }
</style>
