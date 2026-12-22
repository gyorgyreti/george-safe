<script lang="ts">
  import { onMount } from 'svelte';
  import { bubble } from '../lib/bubble';
  import { api, on, isMobile, errText, fmtAgo, applyTheme, type Status, type LocalSettings, type SharedSettings, type SyncStatus, type ImportFile, type ImportPlan, type QuickStatus, type BrowserInfo, type UrlMode } from '../lib/api';
  import Icon from '../lib/Icon.svelte';
  import Generator from './Generator.svelte';
  import Strength from './Strength.svelte';

  let { status, page, onPage }: { status: Status; page: string; onPage: (p: string) => void } = $props();

  let s = $state<LocalSettings | null>(null);
  let shared = $state<SharedSettings | null>(null);
  let sync = $state<SyncStatus>(status.sync);
  let msg = $state('');
  let error = $state('');
  let hasRecovery = $state(status.has_recovery);

  // mesterjelszó
  let oldPw = $state('');
  let newPw = $state('');
  let newPw2 = $state('');
  let recoveryKey = $state('');
  let busy = $state(false);
  let updMsg = $state('');
  let updBusy = $state(false);

  async function checkUpdate() {
    updBusy = true;
    updMsg = '';
    try {
      const u = await api.updateCheck();
      updMsg = u ? `Elérhető a ${u.version} – a fenti sávban telepítheted.` : 'A legfrissebb verziót használod.';
    } catch (e) {
      updMsg = errText(e);
    } finally {
      updBusy = false;
    }
  }

  const PAGES = ([
    ['general', 'Általános'],
    ['tab', 'Fül és panel'],
    ['security', 'Biztonság'],
    ['generator', 'Generátor'],
    ['sync', 'Szinkron'],
    ['browser', 'Böngésző'],
    ['import', 'Import'],
    ['export', 'Export és mentés'],
    ['about', 'Névjegy'],
  ] as const).filter(([k]) => !isMobile || (k !== 'tab' && k !== 'browser'));

  // Lebegő buborék (csak Androidon)
  let bubbleOn = $state(bubble.wanted);
  let bubbleNeedsPermission = $state(false);
  async function toggleBubble(on: boolean) {
    bubbleOn = on;
    bubble.wanted = on;
    try {
      if (!on) {
        bubbleNeedsPermission = false;
        await bubble.hide();
        return;
      }
      const st = await bubble.status();
      if (!st.permission) {
        bubbleNeedsPermission = true;
        await bubble.permit();
        return;
      }
      bubbleNeedsPermission = false;
      await bubble.show();
      flash('A buborék akkor látszik, amikor a Perecix Safe a háttérben van.');
    } catch (e) {
      error = errText(e);
    }
  }
  onMount(() => {
    if (!isMobile) return;
    const f = async () => {
      if (document.visibilityState !== 'visible' || !bubbleOn) return;
      const st = await bubble.status().catch(() => null);
      if (st?.permission && bubbleNeedsPermission) {
        bubbleNeedsPermission = false;
        await bubble.show().catch(() => {});
        flash('A buborék bekapcsolva.');
      }
    };
    document.addEventListener('visibilitychange', f);
    const h = bubble.onHidden(() => (bubbleOn = false));
    return () => {
      document.removeEventListener('visibilitychange', f);
      h.then((x) => x.unregister()).catch(() => {});
    };
  });

  onMount(() => {
    load();
    loadQuick();
    const subs = [
      on('sync-status', (v: SyncStatus) => (sync = v)),
      on('settings-changed', load),
      on('quick-unlock-reset', () => ((quickReset = true), loadQuick())),
    ];
    return () => subs.forEach((p) => p.then((u) => u()));
  });

  // Chrome-bővítmény
  let browser = $state<BrowserInfo | null>(null);
  let newExcl = $state('');
  async function loadBrowser() {
    try {
      browser = await api.browserInfo();
    } catch (e) {
      error = errText(e);
    }
  }
  async function unpair(h: string) {
    await api.browserUnpair(h);
    await loadBrowser();
  }
  function addRule(list: 'autofill_exclusions' | 'never_save', url: string, mode: UrlMode = 'domain') {
    if (!shared || !url.trim()) return;
    shared[list] = [...shared[list], { url: url.trim(), mode }];
    commitShared();
  }
  function removeRule(list: 'autofill_exclusions' | 'never_save', i: number) {
    if (!shared) return;
    shared[list] = shared[list].filter((_, j) => j !== i);
    commitShared();
  }
  $effect(() => {
    if (page === 'browser') loadBrowser();
  });

  async function load() {
    s = await api.getSettings();
    shared = await api.getShared();
    sync = await api.syncStatus();
  }

  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  function commit() {
    if (!s) return;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      try {
        await api.setSettings($state.snapshot(s!) as LocalSettings);
        applyTheme(s!.theme);
        error = '';
        flash('Mentve.');
      } catch (e) {
        error = errText(e);
        s = await api.getSettings();
      }
    }, 250);
  }

  async function commitShared() {
    if (!shared) return;
    await api.setShared($state.snapshot(shared) as SharedSettings);
    flash('Mentve.');
  }

  function flash(t: string) {
    msg = t;
    setTimeout(() => msg === t && (msg = ''), 2000);
  }

  async function changePw(e: Event) {
    e.preventDefault();
    error = '';
    if (newPw.length < 8) return (error = 'Az új mesterjelszó legalább 8 karakter legyen.');
    if (newPw !== newPw2) return (error = 'A két új jelszó nem egyezik.');
    busy = true;
    try {
      const hadRecovery = await api.changePassword(oldPw, newPw);
      oldPw = newPw = newPw2 = '';
      if (hadRecovery) {
        hasRecovery = false;
        recoveryKey = '';
      }
      flash(
        'A mesterjelszó megváltozott, és a széf új kulcsot kapott. A többi gépeden a következő szinkronkor az újat kell megadni.' +
          (hadRecovery ? ' A régi helyreállító kulcs érvényét vesztette: készíts újat!' : ''),
      );
    } catch (err) {
      error = errText(err);
    } finally {
      busy = false;
    }
  }

  async function makeRecovery() {
    const { ask } = await import('@tauri-apps/plugin-dialog');
    if (hasRecovery && !(await ask('Új helyreállító kulcs készül; a régi érvényét veszti. Folytatod?', { title: 'Helyreállító kulcs', okLabel: 'Új kulcs', cancelLabel: 'Mégse' }))) return;
    recoveryKey = await api.createRecovery();
    hasRecovery = true;
  }

  async function removeRecovery() {
    await api.removeRecovery();
    hasRecovery = false;
    recoveryKey = '';
  }

  // gyors feloldás
  let quick = $state<QuickStatus | null>(null);
  let quickPw = $state('');
  let quickBusy = $state(false);
  let quickAsk = $state(false);
  let quickReset = $state(false);

  async function loadQuick() {
    quick = await api.quickStatus();
  }

  async function quickOn(ev: Event) {
    ev.preventDefault();
    error = '';
    quickBusy = true;
    try {
      await api.quickEnable(quickPw);
      quickPw = '';
      quickAsk = false;
      quickReset = false;
      await loadQuick();
      flash(`A gyors feloldás bekapcsolva (${quick?.method}).`);
    } catch (e) {
      error = errText(e);
    } finally {
      quickBusy = false;
    }
  }

  async function quickOff() {
    await api.quickDisable();
    await loadQuick();
  }

  // import
  let impFile = $state<ImportFile | null>(null);
  let impPw = $state('');
  let impPlan = $state<ImportPlan | null>(null);
  let impBusy = $state(false);

  async function impPick() {
    error = '';
    impPlan = null;
    impPw = '';
    try {
      impFile = await api.importPick();
      if (impFile && impFile.kind !== 'kdbx') await impPreview();
    } catch (e) {
      error = errText(e);
    }
  }

  async function impPreview(ev?: Event) {
    ev?.preventDefault();
    error = '';
    impBusy = true;
    try {
      impPlan = await api.importPreview(impFile?.kind === 'kdbx' ? impPw : undefined);
      impPw = '';
    } catch (e) {
      error = errText(e);
    } finally {
      impBusy = false;
    }
  }

  async function impCommit() {
    impBusy = true;
    try {
      const n = await api.importCommit();
      flash(n === 1 ? '1 bejegyzés importálva.' : `${n} bejegyzés importálva.`);
      impReset(false);
    } catch (e) {
      error = errText(e);
    } finally {
      impBusy = false;
    }
  }

  function impReset(cancel = true) {
    if (cancel) api.importCancel();
    impFile = null;
    impPlan = null;
    impPw = '';
  }

  async function doExport(kind: 'backup' | 'csv') {
    if (kind === 'csv') {
      const { ask } = await import('@tauri-apps/plugin-dialog');
      const ok = await ask('A CSV-fájlban minden jelszó titkosítatlanul, olvasható szövegként lesz. Csak akkor mentsd, ha tényleg szükséged van rá, és utána töröld.', {
        title: 'Titkosítatlan export',
        kind: 'warning',
        okLabel: 'Megértettem, mentés',
        cancelLabel: 'Mégse',
      });
      if (!ok) return;
    }
    try {
      if (await api.exportTo(kind)) flash(kind === 'csv' ? 'Exportálva. Ne felejtsd el törölni, ha már nem kell.' : 'A titkosított mentés elkészült.');
    } catch (e) {
      error = errText(e);
    }
  }

  async function login() {
    error = '';
    busy = true;
    try {
      await api.syncLogin();
      flash('Bejelentkezve.');
      sync = await api.syncStatus();
    } catch (e) {
      error = errText(e);
    } finally {
      busy = false;
    }
  }

  async function loadClient() {
    try {
      if (await api.installGoogleClient()) {
        sync = await api.syncStatus();
        flash('A Google-kliens betöltve.');
      }
    } catch (e) {
      error = errText(e);
    }
  }

  async function resolve(keep: 'remote' | 'local') {
    const { ask } = await import('@tauri-apps/plugin-dialog');
    const text =
      keep === 'remote'
        ? 'A Google-fiókodban lévő széf lesz az érvényes ezen a gépen. A mostani helyi széf egy biztonsági mentésbe kerül az adatmappában. Utána a Drive-on lévő széf mesterjelszavával kell feloldani.'
        : 'Ennek a gépnek a széfje felülírja a Google-fiókodban lévőt. A többi gépeden lévő eltérő széf ezzel nem szinkronizál tovább.';
    if (!(await ask(text, { title: 'Melyik széf maradjon?', kind: 'warning', okLabel: 'Folytatás', cancelLabel: 'Mégse' }))) return;
    try {
      await api.syncResolve(keep);
      flash('Kész.');
    } catch (e) {
      error = errText(e);
    }
  }
</script>

<div class="wrap">
  <nav aria-label="Beállítások oldalai">
    <h1>Beállítások</h1>
    {#each PAGES as [k, label]}
      <button class:active={page === k} onclick={() => onPage(k)}>{label}</button>
    {/each}
  </nav>
  <div class="content">
    {#if msg}<div class="msg" role="status">{msg}</div>{/if}
    {#if error}<div class="error box" role="alert">{error}</div>{/if}

    {#if s && page === 'general'}
      <h2>Általános</h2>
      <section>
        <label class="line">Téma
          <select bind:value={s.theme} onchange={commit}><option value="light">Világos</option><option value="dark">Sötét</option><option value="system">A rendszer szerint</option></select>
        </label>
        {#if !isMobile}<label class="check"><input type="checkbox" bind:checked={s.autostart} onchange={commit} />Indítás a rendszerrel (bejelentkezéskor)</label>{/if}
      </section>
      {#if isMobile}
        <section>
          <h3>Lebegő buborék</h3>
          <label class="check"><input type="checkbox" checked={bubbleOn} onchange={(e) => toggleBubble((e.currentTarget as HTMLInputElement).checked)} />Lebegő lakat más alkalmazások fölött</label>
          <p class="muted small">Koppintásra előjön a Perecix Safe a fülre tett bejegyzésekkel; a jelszó másolása után visszakerülsz az előző alkalmazásba. Húzással áthelyezheted, hosszan nyomva kikapcsol.</p>
          {#if bubbleNeedsPermission}
            <p class="warn">Engedélyezd a Perecix Safe-nek a „Megjelenítés más alkalmazások fölött” lehetőséget, majd gyere vissza ide.</p>
            <div class="btns"><button class="btn" onclick={() => bubble.permit()}>Engedély megadása</button></div>
          {/if}
        </section>
      {/if}
    {:else if s && page === 'tab'}
      <h2>Fül és panel</h2>
      <p class="muted">Ezek a beállítások csak erre a gépre vonatkoznak, kivéve a lista sorrendjét.</p>
      <section>
        <h3>Nyitás és zárás</h3>
        <div class="radios">
          <label class:on={s.open_mode === 'hover'}><input type="radio" bind:group={s.open_mode} value="hover" onchange={commit} />Egérrel rámutatva</label>
          <label class:on={s.open_mode === 'click'}><input type="radio" bind:group={s.open_mode} value="click" onchange={commit} />Kattintásra</label>
        </div>
        <div class="grid2">
          <label class="range">Nyitás késleltetése: {s.open_delay_ms} ms<input type="range" min="0" max="800" step="50" bind:value={s.open_delay_ms} oninput={commit} disabled={s.open_mode === 'click'} /></label>
          <label class="range">Zárás késleltetése: {s.close_delay_ms} ms<input type="range" min="100" max="1500" step="50" bind:value={s.close_delay_ms} oninput={commit} disabled={s.open_mode === 'click'} /></label>
        </div>
      </section>
      <section>
        <h3>A lista sorai</h3>
        <label class="check"><input type="checkbox" bind:checked={s.show_username} onchange={commit} />Felhasználónév a megnevezés alatt (kattintásra másolódik)</label>
        <label class="check"><input type="checkbox" bind:checked={s.user_copy_button} onchange={commit} />Külön gomb a felhasználónév másolásához</label>
        <label class="check"><input type="checkbox" bind:checked={s.totp_button} onchange={commit} />2FA-kód gomb, ha van kód</label>
        <label class="check"><input type="checkbox" bind:checked={s.url_button} onchange={commit} />Webcím megnyitása gomb</label>
        {#if shared}
          <label class="line">Sorrend
            <select bind:value={shared.tab_sort} onchange={commitShared}><option value="manual">Kézi (húzással, A fülön nézetben)</option><option value="alpha">Betűrendben</option><option value="recent">Legutóbb használt elöl</option></select>
          </label>
        {/if}
      </section>
      <section>
        <h3>Megjelenés</h3>
        <div class="line">A fül színe
          <div class="colors">
            {#each ['#141414', '#4E7364', '#1D4ED8', '#B45309', '#6D28D9'] as c}
              <button class="sw" class:on={s.tab_color.toLowerCase() === c.toLowerCase()} style="background:{c}" aria-label="Szín {c}" onclick={() => ((s!.tab_color = c), commit())}></button>
            {/each}
          </div>
        </div>
        <div class="grid3">
          <label class="range">Átlátszóság: {Math.round(s.tab_opacity * 100)}%<input type="range" min="0.2" max="1" step="0.05" bind:value={s.tab_opacity} oninput={commit} /></label>
          <label class="range">A panel szélessége: {s.panel_width} px<input type="range" min="280" max="520" step="8" bind:value={s.panel_width} oninput={commit} /></label>
          <label class="range">Betűméret: {s.font_size} px<input type="range" min="12" max="18" bind:value={s.font_size} oninput={commit} /></label>
        </div>
        <label class="check"><input type="checkbox" bind:checked={s.tab_visible} onchange={commit} />A fül látszik</label>
        <div class="line">
          <span>A fül helye: {({ left: 'bal', right: 'jobb', top: 'felső', bottom: 'alsó' } as Record<string, string>)[s.tab_edge]} szél, {Math.round(s.tab_ratio * 100)}%{s.tab_monitor ? `, ${s.tab_monitor}` : ''}</span>
          <div class="btns">
            <button class="btn" onclick={async () => flash(await api.locateTab())}>Hol a fül?</button>
            <button class="btn" onclick={() => api.resetTab()}>Hely visszaállítása</button>
          </div>
        </div>
      </section>
    {:else if s && page === 'security'}
      <h2>Biztonság</h2>
      <section>
        <h3>Automatikus zárolás</h3>
        <label class="line">Zárolás tétlenség után
          <select bind:value={s.autolock_minutes} onchange={commit}>
            {#each [1, 2, 5, 10, 15, 30, 60, 0] as m}<option value={m}>{m ? `${m} perc` : 'soha'}</option>{/each}
          </select>
        </label>
        <label class="check"><input type="checkbox" bind:checked={s.lock_on_screen_lock} onchange={commit} />Zárolás a képernyő zárolásakor (alvás után mindig zárol)</label>
        <label class="line">Vágólap törlése másolás után
          <select bind:value={s.clipboard_seconds} onchange={commit}>
            {#each [0, 10, 15, 30, 60, 120] as m}<option value={m}>{m ? `${m} mp` : 'soha'}</option>{/each}
          </select>
        </label>
        {#if !isMobile}<label class="check"><input type="checkbox" bind:checked={s.hide_from_capture} onchange={commit} />Az ablakok rejtése képernyőmegosztáskor és képernyőképen</label>
        <p class="muted small">Bekapcsolva a fül, a panel és a szerkesztő nem látszik képernyőmegosztáskor (Teams, Zoom), képernyőképen és távoli elérésnél (pl. TeamViewer) sem. Alapból ki van kapcsolva.</p>{/if}
        <p class="muted small">A másolt jelszó nem kerül a Windows vágólap-előzményeibe és a felhős vágólapra, macOS-en pedig a vágólapkezelők sem mentik. Megjegyzés: bizonyos eszközökön ez eltérhet – egyes vágólapkezelő programok a jelölést figyelmen kívül hagyják, és a törlés előtt elmenthetik a másolt jelszót.</p>
      </section>
      <section>
        <h3>Mesterjelszó módosítása</h3>
        <form class="pwform" onsubmit={changePw}>
          <label class="field"><span>Jelenlegi</span><input type="password" bind:value={oldPw} autocomplete="current-password" /></label>
          <label class="field"><span>Új</span><input type="password" bind:value={newPw} autocomplete="new-password" /></label>
          <Strength password={newPw} />
          <label class="field"><span>Új még egyszer</span><input type="password" bind:value={newPw2} autocomplete="new-password" /></label>
          <div><button class="btn primary" type="submit" disabled={busy}>{busy ? 'Módosítás…' : 'Módosítás'}</button></div>
        </form>
      </section>
      <section>
        <h3>Helyreállító kulcs</h3>
        <p class="muted">Ha elfelejted a mesterjelszót, ezzel a kulccsal még feloldhatod a széfet. Nyomtasd ki vagy írd fel, és tartsd biztonságos helyen.</p>
        {#if recoveryKey}
          <div class="rk mono">{recoveryKey}</div>
          <p class="warn">Ezt a kulcsot most látod utoljára. Írd fel vagy nyomtasd ki, mielőtt elhagyod ezt az oldalt.</p>
          <div class="btns"><button class="btn" onclick={() => api.copyText(recoveryKey)}><Icon name="copy" />Másolás</button><button class="btn" onclick={() => window.print()}>Nyomtatás</button></div>
        {/if}
        <div class="btns">
          <button class="btn primary" onclick={makeRecovery}>{hasRecovery ? 'Új helyreállító kulcs' : 'Helyreállító kulcs készítése'}</button>
          {#if hasRecovery}<button class="btn danger" onclick={removeRecovery}>Kulcs érvénytelenítése</button>{/if}
        </div>
      </section>
      {#if shared}
        <section>
          <h3>Gyors feloldás</h3>
          {#if !quick}
            <p class="muted">Ellenőrzés…</p>
          {:else if !quick.available}
            <p class="muted">{quick.method ? `Ezen a gépen nincs beállítva ${quick.method}.` : 'Ezen a rendszeren nincs gyors feloldás.'}{quick.method === 'Windows Hello' ? ' A Gépház › Fiókok › Bejelentkezési lehetőségek alatt kapcsolható be (PIN, ujjlenyomat vagy arc).' : ''}</p>
          {:else}
            <p class="muted">Feloldás {quick.method === 'Windows Hello' ? 'Windows Hellóval (PIN, ujjlenyomat vagy arcfelismerés)' : 'Touch ID-val (vagy a Mac jelszavával)'} a mesterjelszó helyett. Gépenként kell bekapcsolni.</p>
            {#if quickReset}<p class="warn">A mesterjelszó megváltozott, ezért a gyors feloldás kikapcsolt. Kapcsold be újra.</p>{/if}
            {#if quick.enabled}
              <div class="line"><span>Bekapcsolva{quick.blocked ? ` – most nem használható: ${quick.blocked}` : ''}</span><button class="btn" onclick={quickOff}>Kikapcsolás</button></div>
            {:else if quickAsk}
              <form class="pwform" onsubmit={quickOn}>
                <label class="field"><span>Mesterjelszó (megerősítéshez)</span><input type="password" bind:value={quickPw} autocomplete="current-password" /></label>
                <div class="btns">
                  <button class="btn primary" type="submit" disabled={quickBusy || !quickPw}>{quickBusy ? `Várakozás: ${quick.method}…` : 'Bekapcsolás'}</button>
                  <button class="btn" type="button" onclick={() => ((quickAsk = false), (quickPw = ''))}>Mégse</button>
                </div>
              </form>
            {:else}
              <div><button class="btn primary" onclick={() => (quickAsk = true)}>Bekapcsolás</button></div>
            {/if}
          {/if}
          <label class="line">A mesterjelszót így is kéri
            <select bind:value={shared.quick_unlock_days} onchange={commitShared}>
              {#each [1, 3, 7, 14, 30, 60, 90] as d}<option value={d}>{d} naponta</option>{/each}
            </select>
          </label>
          <p class="muted small">Hogy el ne felejtsd, a megadott időnként a mesterjelszót is meg kell adni. Ez a beállítás minden gépeden ugyanaz.</p>
        </section>
      {/if}
    {:else if page === 'generator'}
      <h2>Generátor</h2>
      <p class="muted">Az alapértelmezett beállítások minden gépeden ugyanezek.</p>
      <section><Generator saveDefaults /></section>
    {:else if page === 'sync'}
      <h2>Szinkron</h2>
      <section>
        {#if !sync.client_configured}
          <p>A Google-bejelentkezéshez kell egy OAuth-kliensfájl (google_client.json). A telepítőbe épített kliens hiányzik, ezért töltsd be kézzel.</p>
          <div><button class="btn" onclick={loadClient}>google_client.json betöltése…</button></div>
        {:else if !sync.signed_in}
          <p>A széf titkosítva a Google Drive-od rejtett alkalmazásmappájába kerül. A Google csak titkosított adatot lát, a program pedig semmi mást nem lát a Drive-odból.</p>
          <div><button class="btn primary" onclick={login} disabled={busy}>{busy ? 'Várakozás a bejelentkezésre…' : 'Bejelentkezés Google-lel'}</button></div>
        {:else}
          <div class="line"><span>Bejelentkezve: <strong>{sync.email || 'Google-fiók'}</strong></span><button class="btn" onclick={() => api.syncLogout()}>Kijelentkezés</button></div>
          <div class="line">
            <span>
              {#if sync.state === 'syncing'}Szinkronizálás…{:else if sync.state === 'error'}<span class="error">Hiba: {sync.error}</span>{:else if sync.state === 'conflict'}<span class="error">{sync.error}</span>{:else}Utolsó szinkron: {fmtAgo(sync.last_sync)}{/if}
            </span>
            <button class="btn" onclick={() => api.syncNow()}>Szinkron most</button>
          </div>
          {#if sync.state === 'conflict'}
            <div class="btns">
              <button class="btn" onclick={() => resolve('remote')}>A Google-fiókban lévőt tartom meg</button>
              <button class="btn" onclick={() => resolve('local')}>Ennek a gépnek a széfjét tartom meg</button>
            </div>
          {/if}
          <p class="muted small">Helyi módosítás után kb. 1 másodpercen belül feltölt, és 10 másodpercenként megnézi a Drive-ot. Ha ugyanazt a bejegyzést két gépen is módosítod, a később módosított marad meg, a másik jelszava a jelszóelőzményekbe kerül. A fül helye és a gépenkénti beállítások nem szinkronizálódnak.</p>
        {/if}
      </section>
    {:else if s && page === 'browser'}
      <h2>Böngésző</h2>
      <p class="muted">A Perecix Safe Chrome-bővítménye a megadott oldalakon kitölti a belépőmezőket, kérésre be is lép, és felajánlja az új jelszavak mentését. Saját adatot nem tárol: mindent ettől az apptól kér, ezért ennek futnia kell.</p>
      <section>
        <label class="check"><input type="checkbox" bind:checked={s.browser_enabled} onchange={() => { commit(); setTimeout(loadBrowser, 600); }} />Chrome-bővítmény engedélyezése ezen a gépen</label>
        {#if s.browser_enabled}
          <label class="check"><input type="checkbox" bind:checked={s.browser_inline_popup} onchange={commit} />Felugró ablak a fókuszba kerülő belépőmezőknél</label>
          <label class="check"><input type="checkbox" bind:checked={s.browser_launch_auto} onchange={commit} />Ha az app nem fut, automatikus kitöltésre beállított oldalon kérdés nélkül induljon el</label>
        {/if}
      </section>
      {#if s.browser_enabled}
        <section>
          <h3>A bővítmény telepítése</h3>
          <ol class="steps">
            <li>Nyisd meg a Chrome-ban a <span class="mono selectable" title="Kattints rá a kijelöléshez, majd Ctrl+C vagy jobb klikk › Másolás">chrome://extensions</span> oldalt, és kapcsold be jobb felül a <strong>Fejlesztői módot</strong>.</li>
            <li>Kattints a <strong>Kicsomagolt bővítmény betöltése</strong> gombra, és válaszd ki ezt a mappát (másold ki, és illeszd be a megnyíló ablak címsorába):<br /><span class="mono small selectable" title="Kattints rá a kijelöléshez, majd Ctrl+C vagy jobb klikk › Másolás">{browser?.extension_dir ?? ''}</span></li>
            <li>Kattints a bővítmény ikonjára a Chrome-ban, és engedélyezd a párosítást az appban megjelenő ablakban.</li>
          </ol>
          <p class="muted small">A fejlesztői módnak bekapcsolva kell maradnia. Az app frissítésekor a bővítmény is frissül, és magától újratölti magát.</p>
        </section>
        <section>
          <h3>Párosított böngészők</h3>
          {#if browser?.pairings.length}
            {#each browser.pairings as p}
              <div class="line"><span>{p.name} · párosítva {new Date(p.created).toLocaleDateString('hu-HU')}{p.last_seen ? `, utoljára ${fmtAgo(p.last_seen)}` : ''}</span><button class="btn" onclick={() => unpair(p.key_hash)}>Visszavonás</button></div>
            {/each}
          {:else}
            <p class="muted">Még nincs párosított böngésző.</p>
          {/if}
        </section>
        {#if shared}
          <section>
            <h3>Kizárt oldalak</h3>
            <p class="muted small">Ezeken az oldalakon (aldomainekkel együtt) a bővítmény semmit nem csinál. Minden gépeden érvényes.</p>
            {#each shared.autofill_exclusions as r, i}
              <div class="line"><span class="mono">{r.url}</span><button class="btn" onclick={() => removeRule('autofill_exclusions', i)}>Törlés</button></div>
            {/each}
            <form class="line" onsubmit={(e) => { e.preventDefault(); addRule('autofill_exclusions', newExcl); newExcl = ''; }}>
              <input bind:value={newExcl} placeholder="pelda.hu" spellcheck="false" aria-label="Kizárandó domain" />
              <button class="btn" disabled={!newExcl.trim()}>Hozzáadás</button>
            </form>
          </section>
          {#if shared.never_save.length}
            <section>
              <h3>Mentés nélküli oldalak</h3>
              <p class="muted small">Ezeken az oldalakon a bővítmény nem ajánlja fel a jelszó mentését.</p>
              {#each shared.never_save as r, i}
                <div class="line"><span class="mono">{r.url}</span><button class="btn" onclick={() => removeRule('never_save', i)}>Törlés</button></div>
              {/each}
            </section>
          {/if}
        {/if}
      {/if}
    {:else if page === 'import'}
      <h2>Import</h2>
      <section>
        <p class="muted">Bejegyzések áthozása más jelszókezelőből vagy böngészőből. Előbb mentsd ki onnan az adatokat egy fájlba:</p>
        <ul class="muted small formats">
          <li><strong>KeePass, KeePassXC:</strong> az adatbázisfájl (.kdbx) közvetlenül, a jelszavával; vagy CSV-export</li>
          <li><strong>Bitwarden:</strong> Eszközök › Széf exportálása, „.json” vagy „.csv” (nem a titkosított változat)</li>
          <li><strong>1Password:</strong> Fájl › Exportálás, CSV formátum</li>
          <li><strong>Chrome, Edge:</strong> Beállítások › Jelszavak › Exportálás (CSV)</li>
          <li><strong>Firefox:</strong> Jelszavak (about:logins) › ⋯ › Bejelentkezések exportálása (CSV)</li>
          <li>LastPass és más programok CSV-exportja is többnyire működik</li>
        </ul>
        {#if !impFile}
          <div><button class="btn primary" onclick={impPick}>Fájl kiválasztása…</button></div>
        {:else}
          <p><strong>{impFile.name}</strong></p>
          {#if impFile.kind === 'kdbx' && !impPlan}
            <form class="pwform" onsubmit={impPreview}>
              <label class="field"><span>A KeePass-adatbázis jelszava</span><input type="password" bind:value={impPw} autocomplete="off" /></label>
              <div class="btns">
                <button class="btn primary" type="submit" disabled={impBusy || !impPw}>{impBusy ? 'Megnyitás…' : 'Megnyitás'}</button>
                <button class="btn" type="button" onclick={() => impReset()}>Mégse</button>
              </div>
            </form>
          {:else if impBusy && !impPlan}
            <p class="muted">Beolvasás…</p>
          {:else if impPlan}
            <p>Felismert formátum: <strong>{impPlan.source}</strong></p>
            <p>
              {impPlan.new} új bejegyzés{impPlan.with_totp ? `, ebből ${impPlan.with_totp} 2FA-kulccsal` : ''}.
              {#if impPlan.duplicates}{impPlan.duplicates} már megvan a széfben (vagy kétszer szerepel a fájlban), ezeket kihagyom.{/if}
            </p>
            {#if impPlan.sample.length}
              <p class="muted small">Például: {impPlan.sample.join(', ')}{impPlan.new > impPlan.sample.length ? ', …' : ''}</p>
            {/if}
            <p class="muted small">Az importált bejegyzések nem kerülnek a fülre; a szerkesztőben egyenként feltehetők. A mappák és csoportok címkék lesznek.</p>
            <div class="btns">
              <button class="btn primary" onclick={impCommit} disabled={impBusy || impPlan.new === 0}>{impPlan.new === 0 ? 'Nincs új bejegyzés' : `${impPlan.new} bejegyzés importálása`}</button>
              <button class="btn" onclick={() => impReset()}>Mégse</button>
            </div>
            <p class="muted small">Import után töröld a kimentett fájlt, ha titkosítatlan (CSV vagy JSON): abban minden jelszó olvasható.</p>
          {:else}
            <div class="btns"><button class="btn" onclick={() => impReset()}>Másik fájl</button></div>
          {/if}
        {/if}
      </section>
    {:else if page === 'export'}
      <h2>Export és mentés</h2>
      <section>
        <h3>Titkosított mentés</h3>
        <p class="muted">A széf egy másolata, ugyanazzal a mesterjelszóval. Biztonságosan eltehető pendrive-ra vagy felhőbe.</p>
        <div><button class="btn primary" onclick={() => doExport('backup')}>Mentés fájlba…</button></div>
      </section>
      <section>
        <h3>CSV-export</h3>
        <p class="muted">Más jelszókezelőbe költözéshez. A jelszavak titkosítatlanul kerülnek a fájlba.</p>
        <div><button class="btn danger" onclick={() => doExport('csv')}>Export CSV-be…</button></div>
      </section>
    {:else if page === 'about'}
      <h2>Névjegy</h2>
      <section>
        <p><strong>Perecix Safe</strong> {status.version}</p>
        <p class="muted">Titkosítás: Argon2id kulcsszármaztatás (64 MiB, 3 kör) és XChaCha20-Poly1305. A mesterjelszó és a nyers adatok soha nem hagyják el a gépet.</p>
        <p class="muted">Licenc: MIT</p>
        <div class="line"><span>{updMsg || 'A program indításkor és 6 óránként magától keres frissítést.'}</span><button class="btn" onclick={checkUpdate} disabled={updBusy}>{updBusy ? 'Keresés…' : 'Frissítések keresése'}</button></div>
        <div><button class="btn" onclick={() => api.quit()}>Kilépés a programból</button></div>
      </section>
    {/if}
  </div>
</div>

<style>
  .btns {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .formats {
    margin: 0 0 12px;
    padding-left: 18px;
    line-height: 1.6;
  }
  .wrap {
    display: flex;
    min-height: 100%;
  }

  nav {
    width: 220px;
    flex: none;
    background: var(--surface);
    border-right: 1px solid var(--border);
    padding: 24px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  nav h1 {
    font-size: 18px;
    margin: 0 10px 12px;
  }
  nav button {
    border: 0;
    background: none;
    text-align: left;
    padding: 9px 10px;
    border-radius: 8px;
    color: var(--muted);
  }
  nav button:hover {
    background: var(--surface-2);
  }
  nav button.active {
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-weight: 600;
  }
  .content {
    flex: 1;
    padding: 32px 40px;
    max-width: 820px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  h2 {
    margin: 0;
    font-size: 24px;
  }
  h3 {
    margin: 0;
    font-size: 16px;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .small {
    font-size: 12.5px;
  }
  section {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .line select,
  .line input {
    height: 36px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    background: var(--surface);
  }
  .check {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .radios {
    display: flex;
    gap: 10px;
  }
  .radios label {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 14px;
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    cursor: pointer;
  }
  .radios label.on {
    border: 2px solid var(--accent-line);
    background: var(--accent-softer);
  }
  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }
  .grid3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }
  .range {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 13px;
    font-weight: 600;
  }
  .colors {
    display: flex;
    gap: 10px;
  }
  .sw {
    width: 30px;
    height: 30px;
    border-radius: 15px;
    border: 0;
  }
  .sw.on {
    outline: 3px solid var(--accent-line);
    outline-offset: 2px;
  }
  .pwform {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-width: 380px;
  }
  .rk {
    font-size: 17px;
    padding: 14px;
    border: 2px dashed var(--accent-line);
    border-radius: 10px;
    background: var(--accent-softer);
    word-break: break-all;
    user-select: all;
  }
  .warn {
    color: var(--warn-ink);
    background: var(--warn-bg);
    padding: 10px 12px;
    border-radius: 9px;
    font-size: 13px;
  }
  .btns {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  /* Lebegő visszajelzés: nem tolja le a tartalmat mentéskor. */
  .msg {
    position: fixed;
    right: 20px;
    bottom: 20px;
    z-index: 50;
    max-width: min(460px, calc(100vw - 40px));
    background: var(--ok-bg);
    color: var(--ok-ink);
    padding: 10px 14px;
    border-radius: 9px;
    font-size: 13px;
    box-shadow: var(--shadow);
    pointer-events: none;
  }
  .box {
    padding: 10px 14px;
    background: var(--danger-bg);
    border-radius: 9px;
  }
  .steps {
    margin: 0;
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    line-height: 1.5;
  }
  .steps .mono {
    font-family: ui-monospace, Consolas, monospace;
    word-break: break-all;
  }
  @media (max-width: 760px) {
    .wrap {
      flex-direction: column;
    }
    nav {
      width: auto;
      flex-direction: row;
      overflow-x: auto;
      padding: 8px;
      border-right: 0;
      border-bottom: 1px solid var(--border);
      gap: 4px;
    }
    nav h1 {
      display: none;
    }
    nav button {
      white-space: nowrap;
      flex: none;
    }
    .content {
      padding: 18px 16px 32px;
    }
  }
  .selectable {
    user-select: all;
    -webkit-user-select: all;
    cursor: text;
  }
</style>
