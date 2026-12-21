<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errText, colorFor, initial, fmtDate, type Detail, type TotpCode } from '../lib/api';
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

  async function flag(f: 'favorite' | 'on_tab') {
    if (!d) return;
    await api.setFlag(id, f, !d[f]);
  }

  async function act(a: 'trash' | 'restore' | 'purge') {
    if (a === 'purge') {
      const { ask } = await import('@tauri-apps/plugin-dialog');
      if (!(await ask('A bejegyzés véglegesen törlődik, minden eszközről. Ez nem vonható vissza.', { title: 'Végleges törlés', kind: 'warning', okLabel: 'Törlés', cancelLabel: 'Mégse' }))) return;
    }
    await api.action(id, a);
    if (a !== 'restore') onGone();
  }
</script>

{#if error}
  <div class="pad error">{error}</div>
{/if}
{#if d}
  <div class="detail">
    <div class="head">
      <div class="avatar" style="width:48px;height:48px;font-size:20px;border-radius:12px;background:{colorFor(d.title, d.color)}">{initial(d.title)}</div>
      <div class="ht">
        <h1>{d.title}</h1>
        <div class="muted small">Módosítva {fmtDate(d.modified)}{d.deleted ? ` · kukában ${fmtDate(d.deleted)} óta` : ''}</div>
      </div>
      {#if d.deleted}
        <button class="btn" onclick={() => act('restore')}><Icon name="restore" />Visszaállítás</button>
        <button class="btn danger" onclick={() => act('purge')}>Végleges törlés</button>
      {:else}
        <button class="icon-btn" class:fav={d.favorite} title={d.favorite ? 'Kivétel a kedvencek közül' : 'Kedvenc'} aria-label="Kedvenc" aria-pressed={d.favorite} onclick={() => flag('favorite')}><Icon name="star" fill={d.favorite} /></button>
        <button class="btn" onclick={onEdit}><Icon name="edit" />Szerkesztés</button>
        <button class="icon-btn" title="Kukába" aria-label="Kukába" onclick={() => act('trash')}><Icon name="trash" /></button>
      {/if}
    </div>

    <div class="chips">
      <button class="chip" class:accent={d.on_tab} onclick={() => flag('on_tab')} disabled={!!d.deleted} title="Kattints a módosításhoz">{d.on_tab ? 'A fülön látszik' : 'Nincs a fülön'}</button>
      {#each d.tags as t}<span class="chip">#{t}</span>{/each}
      {#if d.expires}<span class="chip">Lejár: {d.expires}</span>{/if}
    </div>

    <div class="fields">
      {#if d.username}
        <div class="f">
          <div class="l">Felhasználónév</div>
          <div class="v">{d.username}</div>
          <div class="b"><button class="btn small" onclick={() => copy('username')}>{flash === 'username' ? 'Másolva' : 'Másolás'}</button></div>
        </div>
      {/if}
      {#if d.password_len}
        <div class="f">
          <div class="l">Jelszó</div>
          <div class="v">
            <div class="mono pw">{shown.password ?? '•'.repeat(Math.min(d.password_len, 24))}</div>
            <div class="str" style="color:{d.strength_bits < 40 ? 'var(--danger)' : d.strength_bits < 60 ? '#b45309' : 'var(--accent-ink)'}"><div class="bar"><div style="width:{Math.min(100, d.strength_bits)}%;background:currentColor"></div></div><span>{d.strength_label} · {Math.round(d.strength_bits)} bit</span></div>
          </div>
          <div class="b">
            <button class="btn small" onclick={() => toggle('password')}>{shown.password !== undefined ? 'Elrejt' : 'Mutat'}</button>
            <button class="btn small primary" onclick={() => copy('password')}>{flash === 'password' ? 'Másolva' : 'Másolás'}</button>
          </div>
        </div>
      {/if}
      {#if d.has_totp}
        <div class="f">
          <div class="l">2FA-kód</div>
          <div class="v totp">
            {#if code}<span class="mono code">{code.code.replace(/^(\d{3})(\d+)$/, '$1 $2')}</span><span class="muted small">még {code.remaining} mp</span>{:else}<span class="error">Hibás 2FA-kulcs</span>{/if}
          </div>
          <div class="b"><button class="btn small" onclick={() => copy('totp')}>{flash === 'totp' ? 'Másolva' : 'Másolás'}</button></div>
        </div>
      {/if}
      {#each d.urls as u, i}
        <div class="f">
          <div class="l">{i === 0 ? 'Webcím' : ''}</div>
          <div class="v url">{u}</div>
          <div class="b">
            {#if i === 0}<button class="btn small" onclick={() => api.openUrl(id)}>Megnyitás</button>{/if}
          </div>
        </div>
      {/each}
      {#each d.custom_fields as cf, i}
        <div class="f">
          <div class="l">{cf.name || 'Mező'}</div>
          <div class="v" class:mono={cf.hidden}>{cf.hidden ? (shown[`custom:${i}`] ?? '••••••••') : cf.value}</div>
          <div class="b">
            {#if cf.hidden}<button class="btn small" onclick={() => toggle(`custom:${i}`)}>{shown[`custom:${i}`] !== undefined ? 'Elrejt' : 'Mutat'}</button>{/if}
            <button class="btn small" onclick={() => copy(`custom:${i}`)}>{flash === `custom:${i}` ? 'Másolva' : 'Másolás'}</button>
          </div>
        </div>
      {/each}
      {#if d.notes}
        <div class="f">
          <div class="l">Megjegyzés</div>
          <div class="v notes">{d.notes}</div>
          <div class="b"></div>
        </div>
      {/if}
    </div>

    {#if d.history.length}
      <div class="hist">
        <h2>Jelszóelőzmények</h2>
        {#each d.history as when, i}
          <div class="hrow">
            <span class="muted">{fmtDate(when)} – előző jelszó</span>
            <span class="mono">{shown[`history:${i}`] ?? '••••••••'}</span>
            <button class="btn small" onclick={() => toggle(`history:${i}`)}>{shown[`history:${i}`] !== undefined ? 'Elrejt' : 'Mutat'}</button>
            <button class="btn small" onclick={() => copy(`history:${i}`)}>{flash === `history:${i}` ? 'Másolva' : 'Másolás'}</button>
          </div>
        {/each}
      </div>
    {/if}
    <div class="meta muted small">Létrehozva {fmtDate(d.created)} · jelszó utoljára módosítva {fmtDate(d.password_changed)}</div>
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
  .str {
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
    font-size: 12px;
    color: var(--accent-ink);
    font-weight: 600;
  }
  .bar {
    width: 120px;
    height: 6px;
    border-radius: 3px;
    background: var(--border);
  }
  .bar div {
    height: 6px;
    border-radius: 3px;
    background: var(--accent);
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
    color: var(--accent);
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
</style>
