<script lang="ts">
  import { tr, locale } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { bubble } from '../lib/bubble';
  import { declineQuickOffer } from '../lib/quick-offer';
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

  // master password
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
      updMsg = u ? tr(`Elérhető a ${u.version} – a fenti sávban telepítheted.`, `Version ${u.version} is available. You can install it from the bar above.`) : tr('A legfrissebb verziót használod.', 'You are using the latest version.');
    } catch (e) {
      updMsg = errText(e);
    } finally {
      updBusy = false;
    }
  }

  const PAGES = ([
    ['general', tr('Általános', 'General')],
    ['tab', tr('Fül és panel', 'Tab and panel')],
    ['security', tr('Biztonság', 'Security')],
    ['generator', tr('Generátor', 'Generator')],
    ['sync', tr('Szinkron', 'Sync')],
    ['browser', tr('Böngésző', 'Browser')],
    ['import', 'Import'],
    ['export', tr('Export és mentés', 'Export and backup')],
    ['about', tr('Névjegy', 'About')],
  ] as const).filter(([k]) => !isMobile || (k !== 'tab' && k !== 'browser'));

  // Floating padlock (only on Android)
  let bubbleOn = $state(false);
  let bubbleNeedsPermission = $state(false);
  async function loadBubble() {
    const st = await bubble.status().catch(() => null);
    if (!st) return;
    bubbleOn = st.on !== false;
    // Back from the phone's settings with the permission: it starts at once.
    if (bubbleOn && st.permission && !st.running) await bubble.show().catch(() => {});
    if (bubbleNeedsPermission && st.permission) flash(tr('A lebegő lakat bekapcsolva.', 'The floating padlock is on.'));
    bubbleNeedsPermission = bubbleOn && !st.permission;
  }
  async function toggleBubble(on: boolean) {
    bubbleOn = on;
    try {
      if (!on) {
        bubbleNeedsPermission = false;
        await bubble.hide();
        return;
      }
      if (!(await bubble.status()).permission) {
        bubbleNeedsPermission = true;
        await bubble.show().catch(() => {}); // the choice is kept, it starts once it is allowed
        await bubble.permit();
        return;
      }
      await bubble.show();
      flash(tr('A lebegő lakat akkor látszik, amikor a Perecix Safe a háttérben van.', 'The floating padlock is visible while Perecix Safe is in the background.'));
    } catch (e) {
      error = errText(e);
    }
  }
  onMount(() => {
    if (!isMobile) return;
    loadBubble();
    // It may have been allowed in the phone's settings, or turned off with a long press.
    const f = () => document.visibilityState === 'visible' && loadBubble();
    document.addEventListener('visibilitychange', f);
    return () => document.removeEventListener('visibilitychange', f);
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

  // Chrome extension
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
        flash(tr('Mentve.', 'Saved.'));
      } catch (e) {
        error = errText(e);
        s = await api.getSettings();
      }
    }, 250);
  }

  async function commitShared() {
    if (!shared) return;
    await api.setShared($state.snapshot(shared) as SharedSettings);
    flash(tr('Mentve.', 'Saved.'));
  }

  function flash(t: string) {
    msg = t;
    setTimeout(() => msg === t && (msg = ''), 2000);
  }

  async function changePw(e: Event) {
    e.preventDefault();
    error = '';
    if (newPw.length < 8) return (error = tr('Az új mesterjelszó legalább 8 karakter legyen.', 'The new master password must be at least 8 characters long.'));
    if (newPw !== newPw2) return (error = tr('A két új jelszó nem egyezik.', 'The two new passwords don\'t match.'));
    busy = true;
    try {
      const hadRecovery = await api.changePassword(oldPw, newPw);
      oldPw = newPw = newPw2 = '';
      if (hadRecovery) {
        hasRecovery = false;
        recoveryKey = '';
      }
      flash(
        tr('A mesterjelszó megváltozott, és a széf új kulcsot kapott. A többi gépeden a következő szinkronkor az újat kell megadni.', 'The master password has changed and the vault has a new key. Your other devices will ask for the new one at the next sync.') +
          (hadRecovery ? tr(' A régi helyreállító kulcs érvényét vesztette: készíts újat!', ' The old recovery key is no longer valid: create a new one!') : ''),
      );
    } catch (err) {
      error = errText(err);
    } finally {
      busy = false;
    }
  }

  async function makeRecovery() {
    const { ask } = await import('@tauri-apps/plugin-dialog');
    if (hasRecovery && !(await ask(tr('Új helyreállító kulcs készül; a régi érvényét veszti. Folytatod?', 'A new recovery key will be created and the old one will stop working. Continue?'), { title: tr('Helyreállító kulcs', 'Recovery key'), okLabel: tr('Új kulcs', 'New key'), cancelLabel: tr('Mégse', 'Cancel') }))) return;
    recoveryKey = await api.createRecovery();
    hasRecovery = true;
  }

  async function removeRecovery() {
    await api.removeRecovery();
    hasRecovery = false;
    recoveryKey = '';
  }

  // quick unlock
  let quick = $state<QuickStatus | null>(null);
  let quickPw = $state('');
  let quickBusy = $state(false);
  let quickAsk = $state(false);
  let quickReset = $state(false);

  const quickHint = $derived(
    quick?.method === 'Windows Hello'
      ? tr('Feloldás Windows Hellóval (PIN, ujjlenyomat vagy arcfelismerés) a mesterjelszó helyett. Gépenként kell bekapcsolni.', 'Unlock with Windows Hello (PIN, fingerprint or face recognition) instead of the master password. Turn it on separately on each device.')
      : quick?.method === 'Touch ID'
        ? tr('Feloldás Touch ID-val (vagy a Mac jelszavával) a mesterjelszó helyett. Gépenként kell bekapcsolni.', "Unlock with Touch ID (or the Mac's password) instead of the master password. Turn it on separately on each device.")
        : tr('Feloldás ujjlenyomattal a mesterjelszó helyett. Gépenként kell bekapcsolni.', 'Unlock with your fingerprint instead of the master password. Turn it on separately on each device.'),
  );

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
      flash(tr(`A gyors feloldás bekapcsolva (${quick?.method}).`, `Quick unlock is on (${quick?.method}).`));
    } catch (e) {
      error = errText(e);
    } finally {
      quickBusy = false;
    }
  }

  async function quickOff() {
    await api.quickDisable();
    declineQuickOffer();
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
      flash(tr(`${n} bejegyzés importálva.`, n === 1 ? '1 entry imported.' : `${n} entries imported.`));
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
      const ok = await ask(tr('A CSV-fájlban minden jelszó titkosítatlanul, olvasható szövegként lesz. Csak akkor mentsd, ha tényleg szükséged van rá, és utána töröld. A Kulcsok típusú elemek nem kerülnek bele.', 'The CSV file will contain every password unencrypted, as readable text. Save it only if you really need it, and delete it afterwards. Items of the Keys type are not included.'), {
        title: tr('Titkosítatlan export', 'Unencrypted export'),
        kind: 'warning',
        okLabel: tr('Megértettem, mentés', 'I understand, save'),
        cancelLabel: tr('Mégse', 'Cancel'),
      });
      if (!ok) return;
    }
    try {
      if (await api.exportTo(kind)) flash(kind === 'csv' ? tr('Exportálva. Ne felejtsd el törölni, ha már nem kell.', 'Exported. Remember to delete the file when you no longer need it.') : tr('A titkosított mentés elkészült.', 'The encrypted backup is ready.'));
    } catch (e) {
      error = errText(e);
    }
  }

  async function login() {
    error = '';
    busy = true;
    try {
      await api.syncLogin();
      flash(tr('Bejelentkezve.', 'Signed in.'));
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
        flash(tr('A Google-kliens betöltve.', 'The Google client is loaded.'));
      }
    } catch (e) {
      error = errText(e);
    }
  }

  async function resolve(keep: 'remote' | 'local') {
    const { ask } = await import('@tauri-apps/plugin-dialog');
    const text =
      keep === 'remote'
        ? tr('A Google-fiókodban lévő széf lesz az érvényes ezen a gépen. A mostani helyi széf egy biztonsági mentésbe kerül az adatmappában. Utána a Drive-on lévő széf mesterjelszavával kell feloldani.', 'The vault in your Google account will be used on this device. The current local vault is backed up in the data folder. After that, unlock with the master password of the vault on Drive.')
        : tr('Ennek a gépnek a széfje felülírja a Google-fiókodban lévőt. A többi gépeden lévő eltérő széf ezzel nem szinkronizál tovább.', 'The vault on this device overwrites the one in your Google account. A different vault on your other devices will no longer sync with it.');
    if (!(await ask(text, { title: tr('Melyik széf maradjon?', 'Which vault do you want to keep?'), kind: 'warning', okLabel: tr('Folytatás', 'Continue'), cancelLabel: tr('Mégse', 'Cancel') }))) return;
    try {
      await api.syncResolve(keep);
      flash(tr('Kész.', 'Done.'));
    } catch (e) {
      error = errText(e);
    }
  }
</script>

<div class="wrap">
  <nav aria-label={tr('Beállítások oldalai', 'Settings pages')}>
    <h1>{tr('Beállítások', 'Settings')}</h1>
    {#each PAGES as [k, label]}
      <button class:active={page === k} onclick={() => onPage(k)}>{label}</button>
    {/each}
  </nav>
  <div class="content">
    {#if msg}<div class="msg" role="status">{msg}</div>{/if}
    {#if error}<div class="error box" role="alert">{error}</div>{/if}

    {#if s && page === 'general'}
      <h2>{tr('Általános', 'General')}</h2>
      <section>
        <label class="line">{tr('Téma', 'Theme')}
          <select bind:value={s.theme} onchange={commit}><option value="light">{tr('Világos', 'Light')}</option><option value="dark">{tr('Sötét', 'Dark')}</option><option value="system">{tr('A rendszer szerint', 'Same as system')}</option></select>
        </label>
        <label class="line">{tr('Nyelv (Language)', 'Language')}
          <select bind:value={s.language} onchange={commit}><option value="system">{tr('A rendszer szerint', 'Same as system')}</option><option value="hu">Magyar</option><option value="en">English</option></select>
        </label>
        {#if !isMobile}<label class="check"><input type="checkbox" bind:checked={s.autostart} onchange={commit} />{tr('Indítás a rendszerrel (bejelentkezéskor)', 'Start with the system (when you sign in)')}</label>{/if}
      </section>
      {#if isMobile}
        <section>
          <h3>{tr('Lebegő lakat', 'Floating padlock')}</h3>
          <label class="check"><input type="checkbox" checked={bubbleOn} onchange={(e) => toggleBubble((e.currentTarget as HTMLInputElement).checked)} />{tr('Lebegő lakat más alkalmazások fölött', 'Floating padlock over other apps')}</label>
          <p class="muted small">{tr('Koppintásra egy kis ablak nyílik az éppen használt alkalmazás fölött, csak a fülre tett bejegyzésekkel; egy koppintás másolja a jelszót, és az ablak bezárul. Húzással áthelyezheted; ha az alul megjelenő X-re húzod, a Perecix Safe következő megnyitásáig eltűnik; hosszan nyomva kikapcsol.', 'Tap it to open a small panel above the app you are using, with only the entries on the tab; one tap copies the password and closes the panel. Drag it to move it, or onto the X at the bottom to hide it until you next open Perecix Safe; press and hold to turn it off.')}</p>
          {#if bubbleNeedsPermission}
            <p class="warn">{tr('A telefon listájában válaszd a Perecix Safe-et, és engedélyezd a „Megjelenítés más alkalmazások fölött” lehetőséget, majd gyere vissza ide. Ha a telefon nem hagyja bekapcsolni: Beállítások › Alkalmazások › Perecix Safe › ⋮ › Korlátozott beállítások engedélyezése.', 'Choose Perecix Safe in the phone\'s list and allow it to “Display over other apps”, then come back here. If the phone does not let you turn it on: Settings › Apps › Perecix Safe › ⋮ › Allow restricted settings.')}</p>
            <div class="btns"><button class="btn" onclick={() => bubble.permit()}>{tr('Engedély megadása', 'Give permission')}</button></div>
          {/if}
        </section>
      {/if}
    {:else if s && page === 'tab'}
      <h2>{tr('Fül és panel', 'Tab and panel')}</h2>
      <p class="muted">{tr('Ezek a beállítások csak erre a gépre vonatkoznak, kivéve a lista sorrendjét.', 'These settings apply to this computer only, except for the list order.')}</p>
      <section>
        <h3>{tr('Nyitás és zárás', 'Opening and closing')}</h3>
        <div class="radios">
          <label class:on={s.open_mode === 'hover'}><input type="radio" bind:group={s.open_mode} value="hover" onchange={commit} />{tr('Egérrel rámutatva', 'On hover')}</label>
          <label class:on={s.open_mode === 'click'}><input type="radio" bind:group={s.open_mode} value="click" onchange={commit} />{tr('Kattintásra', 'On click')}</label>
        </div>
        <div class="grid2">
          <label class="range">{tr('Nyitás késleltetése', 'Opening delay')}: {s.open_delay_ms} ms<input type="range" min="0" max="800" step="50" bind:value={s.open_delay_ms} oninput={commit} disabled={s.open_mode === 'click'} /></label>
          <label class="range">{tr('Zárás késleltetése', 'Closing delay')}: {s.close_delay_ms} ms<input type="range" min="100" max="1500" step="50" bind:value={s.close_delay_ms} oninput={commit} disabled={s.open_mode === 'click'} /></label>
        </div>
      </section>
      <section>
        <h3>{tr('A lista sorai', 'List rows')}</h3>
        <label class="check"><input type="checkbox" bind:checked={s.show_username} onchange={commit} />{tr('Felhasználónév a megnevezés alatt (kattintásra másolódik)', 'Username under the name (click to copy)')}</label>
        <label class="check"><input type="checkbox" bind:checked={s.user_copy_button} onchange={commit} />{tr('Külön gomb a felhasználónév másolásához', 'Separate button for copying the username')}</label>
        <label class="check"><input type="checkbox" bind:checked={s.totp_button} onchange={commit} />{tr('2FA-kód gomb, ha van kód', '2FA code button if there is a code')}</label>
        <label class="check"><input type="checkbox" bind:checked={s.url_button} onchange={commit} />{tr('Webcím megnyitása gomb', 'Open web address button')}</label>
        {#if shared}
          <label class="line">{tr('Sorrend', 'Order')}
            <select bind:value={shared.tab_sort} onchange={commitShared}><option value="manual">{tr('Kézi (húzással, A fülön nézetben)', 'Manual (by dragging, in the On the tab view)')}</option><option value="alpha">{tr('Betűrendben', 'Alphabetical')}</option><option value="recent">{tr('Legutóbb használt elöl', 'Most recently used first')}</option></select>
          </label>
        {/if}
      </section>
      <section>
        <h3>{tr('Megjelenés', 'Appearance')}</h3>
        <div class="line">{tr('A fül színe', 'Tab color')}
          <div class="colors">
            {#each ['#141414', '#4E7364', '#1D4ED8', '#B45309', '#6D28D9'] as c}
              <button class="sw" class:on={s.tab_color.toLowerCase() === c.toLowerCase()} style="background:{c}" aria-label={tr(`Szín ${c}`, `Color ${c}`)} onclick={() => ((s!.tab_color = c), commit())}></button>
            {/each}
          </div>
        </div>
        <div class="grid3">
          <label class="range">{tr('Átlátszóság', 'Opacity')}: {Math.round(s.tab_opacity * 100)}%<input type="range" min="0.2" max="1" step="0.05" bind:value={s.tab_opacity} oninput={commit} /></label>
          <label class="range">{tr('A panel szélessége', 'Panel width')}: {s.panel_width} px<input type="range" min="280" max="520" step="8" bind:value={s.panel_width} oninput={commit} /></label>
          <label class="range">{tr('Betűméret', 'Font size')}: {s.font_size} px<input type="range" min="12" max="18" bind:value={s.font_size} oninput={commit} /></label>
        </div>
        <label class="check"><input type="checkbox" bind:checked={s.tab_visible} onchange={commit} />{tr('A fül látszik', 'Show the tab')}</label>
        <div class="line">
          <span>{tr('A fül helye', 'Tab position')}: {({ left: tr('bal szél', 'left edge'), right: tr('jobb szél', 'right edge'), top: tr('felső szél', 'top edge'), bottom: tr('alsó szél', 'bottom edge') } as Record<string, string>)[s.tab_edge]}, {Math.round(s.tab_ratio * 100)}%{s.tab_monitor ? `, ${s.tab_monitor}` : ''}</span>
          <div class="btns">
            <button class="btn" onclick={async () => flash(await api.locateTab())}>{tr('Hol a fül?', 'Where is the tab?')}</button>
            <button class="btn" onclick={() => api.resetTab()}>{tr('Hely visszaállítása', 'Reset position')}</button>
          </div>
        </div>
      </section>
    {:else if s && page === 'security'}
      <h2>{tr('Biztonság', 'Security')}</h2>
      <section>
        <h3>{tr('Automatikus zárolás', 'Automatic lock')}</h3>
        <label class="line">{tr('Zárolás tétlenség után', 'Lock after inactivity')}
          <select bind:value={s.autolock_minutes} onchange={commit}>
            {#each [1, 2, 5, 10, 15, 30, 60, 0] as m}<option value={m}>{m ? tr(`${m} perc`, `${m} min`) : tr('soha', 'never')}</option>{/each}
          </select>
        </label>
        <label class="check"><input type="checkbox" bind:checked={s.lock_on_screen_lock} onchange={commit} />{tr('Zárolás a képernyő zárolásakor (alvás után mindig zárol)', 'Lock when the screen locks (it always locks after sleep)')}</label>
        <label class="line">{tr('Vágólap törlése másolás után', 'Clear clipboard after copying')}
          <select bind:value={s.clipboard_seconds} onchange={commit}>
            {#each [0, 10, 15, 30, 60, 120] as m}<option value={m}>{m ? tr(`${m} mp`, `${m} s`) : tr('soha', 'never')}</option>{/each}
          </select>
        </label>
        {#if !isMobile}<label class="check"><input type="checkbox" bind:checked={s.hide_from_capture} onchange={commit} />{tr('Az ablakok rejtése képernyőmegosztáskor és képernyőképen', 'Hide the windows in screen sharing and screenshots')}</label>
        <p class="muted small">{tr('Bekapcsolva a fül, a panel és a szerkesztő nem látszik képernyőmegosztáskor (Teams, Zoom), képernyőképen és távoli elérésnél (pl. TeamViewer) sem. Alapból ki van kapcsolva.', 'When on, the tab, the panel and the editor are not visible in screen sharing (Teams, Zoom), screenshots or remote access (e.g. TeamViewer). It is off by default.')}</p>{/if}
        <p class="muted small">{tr('A másolt jelszó nem kerül a Windows vágólap-előzményeibe és a felhős vágólapra, macOS-en pedig a vágólapkezelők sem mentik. Megjegyzés: bizonyos eszközökön ez eltérhet – egyes vágólapkezelő programok a jelölést figyelmen kívül hagyják, és a törlés előtt elmenthetik a másolt jelszót.', 'Copied passwords are kept out of the Windows clipboard history and the cloud clipboard, and on macOS clipboard managers don\'t save them either. Note: this may differ on some devices. Some clipboard managers ignore the marking and may save a copied password before it is cleared.')}</p>
      </section>
      <section>
        <h3>{tr('Mesterjelszó módosítása', 'Change master password')}</h3>
        <form class="pwform" onsubmit={changePw}>
          <label class="field"><span>{tr('Jelenlegi', 'Current')}</span><input type="password" bind:value={oldPw} autocomplete="current-password" /></label>
          <label class="field"><span>{tr('Új', 'New')}</span><input type="password" bind:value={newPw} autocomplete="new-password" /></label>
          <Strength password={newPw} />
          <label class="field"><span>{tr('Új még egyszer', 'New again')}</span><input type="password" bind:value={newPw2} autocomplete="new-password" /></label>
          <div><button class="btn primary" type="submit" disabled={busy}>{busy ? tr('Módosítás…', 'Changing…') : tr('Módosítás', 'Change')}</button></div>
        </form>
      </section>
      <section>
        <h3>{tr('Helyreállító kulcs', 'Recovery key')}</h3>
        <p class="muted">{tr('Ha elfelejted a mesterjelszót, ezzel a kulccsal még feloldhatod a széfet. Nyomtasd ki vagy írd fel, és tartsd biztonságos helyen.', 'If you forget the master password, you can still unlock the vault with this key. Print it or write it down, and keep it in a safe place.')}</p>
        {#if recoveryKey}
          <div class="rk mono">{recoveryKey}</div>
          <p class="warn">{tr('Ezt a kulcsot most látod utoljára. Írd fel vagy nyomtasd ki, mielőtt elhagyod ezt az oldalt.', 'This is the only time you will see this key. Write it down or print it before you leave this page.')}</p>
          <div class="btns"><button class="btn" onclick={() => api.copyText(recoveryKey)}><Icon name="copy" />{tr('Másolás', 'Copy')}</button><button class="btn" onclick={() => window.print()}>{tr('Nyomtatás', 'Print')}</button></div>
        {/if}
        <div class="btns">
          <button class="btn primary" onclick={makeRecovery}>{hasRecovery ? tr('Új helyreállító kulcs', 'New recovery key') : tr('Helyreállító kulcs készítése', 'Create recovery key')}</button>
          {#if hasRecovery}<button class="btn danger" onclick={removeRecovery}>{tr('Kulcs érvénytelenítése', 'Revoke key')}</button>{/if}
        </div>
      </section>
      {#if shared}
        <section>
          <h3>{tr('Gyors feloldás', 'Quick unlock')}</h3>
          {#if !quick}
            <p class="muted">{tr('Ellenőrzés…', 'Checking…')}</p>
          {:else if !quick.available}
            <p class="muted">{quick.method ? tr(`Ezen a gépen nincs beállítva ${quick.method}.`, `${quick.method} is not set up on this device.`) : tr('Ezen a rendszeren nincs gyors feloldás.', 'Quick unlock is not available on this system.')}{quick.method === 'Windows Hello' ? tr(' A Gépház › Fiókok › Bejelentkezési lehetőségek alatt kapcsolható be (PIN, ujjlenyomat vagy arc).', ' You can turn it on under Settings › Accounts › Sign-in options (PIN, fingerprint or face).') : ''}</p>
          {:else}
            <p class="muted">{quickHint}</p>
            {#if quickReset}<p class="warn">{tr('A mesterjelszó megváltozott, ezért a gyors feloldás kikapcsolt. Kapcsold be újra.', 'The master password has changed, so quick unlock was turned off. Turn it on again.')}</p>{/if}
            {#if quick.enabled}
              <div class="line"><span>{tr('Bekapcsolva', 'On')}{quick.blocked ? tr(` – most nem használható: ${quick.blocked}`, ` – not available now: ${quick.blocked}`) : ''}</span><button class="btn" onclick={quickOff}>{tr('Kikapcsolás', 'Turn off')}</button></div>
            {:else if quickAsk}
              <form class="pwform" onsubmit={quickOn}>
                <label class="field"><span>{tr('Mesterjelszó (megerősítéshez)', 'Master password (to confirm)')}</span><input type="password" bind:value={quickPw} autocomplete="current-password" /></label>
                <div class="btns">
                  <button class="btn primary" type="submit" disabled={quickBusy || !quickPw}>{quickBusy ? tr(`Várakozás: ${quick.method}…`, `Waiting for ${quick.method}…`) : tr('Bekapcsolás', 'Turn on')}</button>
                  <button class="btn" type="button" onclick={() => ((quickAsk = false), (quickPw = ''))}>{tr('Mégse', 'Cancel')}</button>
                </div>
              </form>
            {:else}
              <div><button class="btn primary" onclick={() => (quickAsk = true)}>{tr('Bekapcsolás', 'Turn on')}</button></div>
            {/if}
          {/if}
          <label class="line">{tr('A mesterjelszót így is kéri', 'Still ask for the master password')}
            <select bind:value={shared.quick_unlock_days} onchange={commitShared}>
              {#each [1, 3, 7, 14, 30, 60, 90] as d}<option value={d}>{tr(`${d} naponta`, d === 1 ? 'every day' : `every ${d} days`)}</option>{/each}
            </select>
          </label>
          <p class="muted small">{tr('Hogy el ne felejtsd, a megadott időnként a mesterjelszót is meg kell adni. Ez a beállítás minden gépeden ugyanaz.', 'So that you don\'t forget it, you also need to enter the master password this often. This setting is the same on all your devices.')}</p>
        </section>
      {/if}
    {:else if page === 'generator'}
      <h2>{tr('Generátor', 'Generator')}</h2>
      <p class="muted">{tr('Az alapértelmezett beállítások minden gépeden ugyanezek.', 'The default settings are the same on all your devices.')}</p>
      <section><Generator saveDefaults /></section>
    {:else if page === 'sync'}
      <h2>{tr('Szinkron', 'Sync')}</h2>
      <section>
        {#if !sync.client_configured}
          <p>{tr('A Google-bejelentkezéshez kell egy OAuth-kliensfájl (google_client.json). A telepítőbe épített kliens hiányzik, ezért töltsd be kézzel.', 'Signing in with Google needs an OAuth client file (google_client.json). The one built into the installer is missing, so load it by hand.')}</p>
          <div><button class="btn" onclick={loadClient}>{tr('google_client.json betöltése…', 'Load google_client.json…')}</button></div>
        {:else if !sync.signed_in}
          <p>{tr('A széf titkosítva a Google Drive-od rejtett alkalmazásmappájába kerül. A Google csak titkosított adatot lát, a program pedig semmi mást nem lát a Drive-odból.', 'The vault is stored encrypted in a hidden app folder on your Google Drive. Google sees only encrypted data, and the app sees nothing else on your Drive.')}</p>
          <div><button class="btn primary" onclick={login} disabled={busy}>{busy ? tr('Várakozás a bejelentkezésre…', 'Waiting for sign-in…') : tr('Bejelentkezés Google-lel', 'Sign in with Google')}</button></div>
        {:else}
          <div class="line"><span>{tr('Bejelentkezve', 'Signed in')}: <strong>{sync.email || tr('Google-fiók', 'Google account')}</strong></span><button class="btn" onclick={() => api.syncLogout()}>{tr('Kijelentkezés', 'Sign out')}</button></div>
          <div class="line">
            <span>
              {#if sync.state === 'syncing'}{tr('Szinkronizálás…', 'Syncing…')}{:else if sync.state === 'error'}<span class="error">{tr('Hiba', 'Error')}: {sync.error}</span>{:else if sync.state === 'conflict'}<span class="error">{sync.error}</span>{:else}{tr('Utolsó szinkron', 'Last synced')}: {fmtAgo(sync.last_sync)}{/if}
            </span>
            <button class="btn" onclick={() => api.syncNow()}>{tr('Szinkron most', 'Sync now')}</button>
          </div>
          {#if sync.state === 'conflict'}
            <div class="btns">
              <button class="btn" onclick={() => resolve('remote')}>{tr('A Google-fiókban lévőt tartom meg', 'Keep the one in the Google account')}</button>
              <button class="btn" onclick={() => resolve('local')}>{tr('Ennek a gépnek a széfjét tartom meg', 'Keep the vault on this device')}</button>
            </div>
          {/if}
          <p class="muted small">{tr('Helyi módosítás után kb. 1 másodpercen belül feltölt, és 10 másodpercenként megnézi a Drive-ot. Ha ugyanazt a bejegyzést két gépen is módosítod, a később módosított marad meg, a másik jelszava a jelszóelőzményekbe kerül. A fül helye és a gépenkénti beállítások nem szinkronizálódnak.', 'Local changes are uploaded within about 1 second, and Drive is checked every 10 seconds. If you change the same entry on two devices, the later change is kept and the other password goes into the password history. The tab position and the settings of each device are not synced.')}</p>
        {/if}
      </section>
    {:else if s && page === 'browser'}
      <h2>{tr('Böngésző', 'Browser')}</h2>
      <p class="muted">{tr('A Perecix Safe Chrome-bővítménye a megadott oldalakon kitölti a belépőmezőket, kérésre be is lép, és felajánlja az új jelszavak mentését. Saját adatot nem tárol: mindent ettől az apptól kér, ezért ennek futnia kell.', 'The Perecix Safe extension for Chrome fills in the sign-in fields on the sites you set, signs in if you want it to, and offers to save new passwords. It stores no data of its own: it asks this app for everything, so the app must be running.')}</p>
      <section>
        <label class="check"><input type="checkbox" bind:checked={s.browser_enabled} onchange={() => { commit(); setTimeout(loadBrowser, 600); }} />{tr('Chrome-bővítmény engedélyezése ezen a gépen', 'Allow the Chrome extension on this computer')}</label>
        {#if s.browser_enabled}
          <label class="check"><input type="checkbox" bind:checked={s.browser_inline_popup} onchange={commit} />{tr('Felugró ablak a fókuszba kerülő belépőmezőknél', 'Pop-up next to the sign-in field in focus')}</label>
          <label class="check"><input type="checkbox" bind:checked={s.browser_launch_auto} onchange={commit} />{tr('Ha az app nem fut, automatikus kitöltésre beállított oldalon kérdés nélkül induljon el', 'If the app is not running, start it without asking on sites set to fill in automatically')}</label>
        {/if}
      </section>
      {#if s.browser_enabled}
        <section>
          <h3>{tr('A bővítmény telepítése', 'Install the extension')}</h3>
          <ol class="steps">
            <li>{tr('Nyisd meg a Chrome-ban a', 'In Chrome, open the')} <span class="mono selectable" title={tr('Kattints rá a kijelöléshez, majd Ctrl+C vagy jobb klikk › Másolás', 'Click to select, then Ctrl+C or right-click › Copy')}>chrome://extensions</span> {tr('oldalt, és kapcsold be jobb felül a', 'page and turn on')} <strong>{tr('Fejlesztői módot', 'Developer mode')}</strong>{tr('.', ' in the top right corner.')}</li>
            <li>{tr('Kattints a', 'Click')} <strong>{tr('Kicsomagolt bővítmény betöltése', 'Load unpacked')}</strong> {tr('gombra, és válaszd ki ezt a mappát (másold ki, és illeszd be a megnyíló ablak címsorába):', 'and select this folder (copy it and paste it into the address bar of the window that opens):')}<br /><span class="mono small selectable" title={tr('Kattints rá a kijelöléshez, majd Ctrl+C vagy jobb klikk › Másolás', 'Click to select, then Ctrl+C or right-click › Copy')}>{browser?.extension_dir ?? ''}</span></li>
            <li>{tr('Kattints a bővítmény ikonjára a Chrome-ban, és engedélyezd a párosítást az appban megjelenő ablakban.', 'Click the extension\'s icon in Chrome, and allow the pairing in the window that appears in the app.')}</li>
          </ol>
          <p class="muted small">{tr('A fejlesztői módnak bekapcsolva kell maradnia. Az app frissítésekor a bővítmény is frissül, és magától újratölti magát.', 'Developer mode has to stay on. When the app updates, the extension updates too and reloads itself.')}</p>
        </section>
        <section>
          <h3>{tr('Párosított böngészők', 'Paired browsers')}</h3>
          {#if browser?.pairings.length}
            {#each browser.pairings as p}
              <div class="line"><span>{p.name} · {tr('párosítva', 'paired')} {new Date(p.created).toLocaleDateString(locale)}{p.last_seen ? tr(`, utoljára ${fmtAgo(p.last_seen)}`, `, last seen ${fmtAgo(p.last_seen)}`) : ''}</span><button class="btn" onclick={() => unpair(p.key_hash)}>{tr('Visszavonás', 'Revoke')}</button></div>
            {/each}
          {:else}
            <p class="muted">{tr('Még nincs párosított böngésző.', 'No browsers are paired yet.')}</p>
          {/if}
        </section>
        {#if shared}
          <section>
            <h3>{tr('Kizárt oldalak', 'Excluded sites')}</h3>
            <p class="muted small">{tr('Ezeken az oldalakon (aldomainekkel együtt) a bővítmény semmit nem csinál. Minden gépeden érvényes.', 'The extension does nothing on these sites (including subdomains). Applies on all your devices.')}</p>
            {#each shared.autofill_exclusions as r, i}
              <div class="line"><span class="mono">{r.url}</span><button class="btn" onclick={() => removeRule('autofill_exclusions', i)}>{tr('Törlés', 'Delete')}</button></div>
            {/each}
            <form class="line" onsubmit={(e) => { e.preventDefault(); addRule('autofill_exclusions', newExcl); newExcl = ''; }}>
              <input bind:value={newExcl} placeholder={tr('pelda.hu', 'example.com')} spellcheck="false" aria-label={tr('Kizárandó domain', 'Domain to exclude')} />
              <button class="btn" disabled={!newExcl.trim()}>{tr('Hozzáadás', 'Add')}</button>
            </form>
          </section>
          {#if shared.never_save.length}
            <section>
              <h3>{tr('Mentés nélküli oldalak', 'Sites without saving')}</h3>
              <p class="muted small">{tr('Ezeken az oldalakon a bővítmény nem ajánlja fel a jelszó mentését.', 'On these sites the extension does not offer to save the password.')}</p>
              {#each shared.never_save as r, i}
                <div class="line"><span class="mono">{r.url}</span><button class="btn" onclick={() => removeRule('never_save', i)}>{tr('Törlés', 'Delete')}</button></div>
              {/each}
            </section>
          {/if}
        {/if}
      {/if}
    {:else if page === 'import'}
      <h2>Import</h2>
      <section>
        <p class="muted">{tr('Bejegyzések áthozása más jelszókezelőből vagy böngészőből. Előbb mentsd ki onnan az adatokat egy fájlba:', 'Bring over entries from another password manager or browser. First export the data from there to a file:')}</p>
        <ul class="muted small formats">
          <li><strong>KeePass, KeePassXC:</strong> {tr('az adatbázisfájl (.kdbx) közvetlenül, a jelszavával; vagy CSV-export', 'the database file (.kdbx) directly, with its password; or a CSV export')}</li>
          <li><strong>Bitwarden:</strong> {tr('Eszközök › Széf exportálása, „.json” vagy „.csv” (nem a titkosított változat)', 'Tools › Export vault, “.json” or “.csv” (not the encrypted version)')}</li>
          <li><strong>1Password:</strong> {tr('Fájl › Exportálás, CSV formátum', 'File › Export, CSV format')}</li>
          <li><strong>Chrome, Edge:</strong> {tr('Beállítások › Jelszavak › Exportálás (CSV)', 'Settings › Passwords › Export (CSV)')}</li>
          <li><strong>Firefox:</strong> {tr('Jelszavak (about:logins) › ⋯ › Bejelentkezések exportálása (CSV)', 'Passwords (about:logins) › ⋯ › Export passwords (CSV)')}</li>
          <li>{tr('LastPass és más programok CSV-exportja is többnyire működik', 'CSV exports from LastPass and other apps mostly work too')}</li>
        </ul>
        {#if !impFile}
          <div><button class="btn primary" onclick={impPick}>{tr('Fájl kiválasztása…', 'Choose file…')}</button></div>
        {:else}
          <p><strong>{impFile.name}</strong></p>
          {#if impFile.kind === 'kdbx' && !impPlan}
            <form class="pwform" onsubmit={impPreview}>
              <label class="field"><span>{tr('A KeePass-adatbázis jelszava', 'Password of the KeePass database')}</span><input type="password" bind:value={impPw} autocomplete="off" /></label>
              <div class="btns">
                <button class="btn primary" type="submit" disabled={impBusy || !impPw}>{impBusy ? tr('Megnyitás…', 'Opening…') : tr('Megnyitás', 'Open')}</button>
                <button class="btn" type="button" onclick={() => impReset()}>{tr('Mégse', 'Cancel')}</button>
              </div>
            </form>
          {:else if impBusy && !impPlan}
            <p class="muted">{tr('Beolvasás…', 'Reading…')}</p>
          {:else if impPlan}
            <p>{tr('Felismert formátum', 'Detected format')}: <strong>{impPlan.source}</strong></p>
            <p>
              {tr(`${impPlan.new} új bejegyzés`, `${impPlan.new} new ${impPlan.new === 1 ? 'entry' : 'entries'}`)}{impPlan.with_totp ? tr(`, ebből ${impPlan.with_totp} 2FA-kulccsal`, `, ${impPlan.with_totp} with a 2FA key`) : ''}.
              {#if impPlan.duplicates}{tr(`${impPlan.duplicates} már megvan a széfben (vagy kétszer szerepel a fájlban), ezeket kihagyom.`, `${impPlan.duplicates} already in the vault (or listed twice in the file) will be skipped.`)}{/if}
            </p>
            {#if impPlan.sample.length}
              <p class="muted small">{tr('Például', 'For example')}: {impPlan.sample.join(', ')}{impPlan.new > impPlan.sample.length ? ', …' : ''}</p>
            {/if}
            <p class="muted small">{tr('Az importált bejegyzések nem kerülnek a fülre; a szerkesztőben egyenként feltehetők. A mappák és csoportok címkék lesznek.', 'Imported entries are not put on the tab; you can add them one by one in the editor. Folders and groups become tags.')}</p>
            <div class="btns">
              <button class="btn primary" onclick={impCommit} disabled={impBusy || impPlan.new === 0}>{impPlan.new === 0 ? tr('Nincs új bejegyzés', 'No new entries') : tr(`${impPlan.new} bejegyzés importálása`, impPlan.new === 1 ? 'Import 1 entry' : `Import ${impPlan.new} entries`)}</button>
              <button class="btn" onclick={() => impReset()}>{tr('Mégse', 'Cancel')}</button>
            </div>
            <p class="muted small">{tr('Import után töröld a kimentett fájlt, ha titkosítatlan (CSV vagy JSON): abban minden jelszó olvasható.', 'After importing, delete the exported file if it is unencrypted (CSV or JSON): every password in it is readable.')}</p>
          {:else}
            <div class="btns"><button class="btn" onclick={() => impReset()}>{tr('Másik fájl', 'Another file')}</button></div>
          {/if}
        {/if}
      </section>
    {:else if page === 'export'}
      <h2>{tr('Export és mentés', 'Export and backup')}</h2>
      <section>
        <h3>{tr('Titkosított mentés', 'Encrypted backup')}</h3>
        <p class="muted">{tr('A széf egy másolata, ugyanazzal a mesterjelszóval. Biztonságosan eltehető pendrive-ra vagy felhőbe.', 'A copy of the vault with the same master password. It is safe to keep on a USB stick or in the cloud.')}</p>
        <div><button class="btn primary" onclick={() => doExport('backup')}>{tr('Mentés fájlba…', 'Save to file…')}</button></div>
      </section>
      <section>
        <h3>{tr('CSV-export', 'CSV export')}</h3>
        <p class="muted">{tr('Más jelszókezelőbe költözéshez. A jelszavak titkosítatlanul kerülnek a fájlba.', 'For moving to another password manager. The passwords are written to the file unencrypted.')}</p>
        <div><button class="btn danger" onclick={() => doExport('csv')}>{tr('Export CSV-be…', 'Export to CSV…')}</button></div>
      </section>
    {:else if page === 'about'}
      <h2>{tr('Névjegy', 'About')}</h2>
      <section>
        <p><strong>Perecix Safe</strong> {status.version}</p>
        <p class="muted">{tr('Titkosítás: Argon2id kulcsszármaztatás (64 MiB, 3 kör) és XChaCha20-Poly1305. A mesterjelszó és a nyers adatok soha nem hagyják el a gépet.', 'Encryption: Argon2id key derivation (64 MiB, 3 passes) and XChaCha20-Poly1305. The master password and the unencrypted data never leave this device.')}</p>
        <p class="muted">{tr('Licenc: MIT', 'License: MIT')}</p>
        <div class="line"><span>{updMsg || tr('A program indításkor és 6 óránként magától keres frissítést.', 'The app checks for updates by itself at startup and every 6 hours.')}</span><button class="btn" onclick={checkUpdate} disabled={updBusy}>{updBusy ? tr(tr('Keresés…', 'Checking…'), 'Search…') : tr('Frissítések keresése', 'Check for updates')}</button></div>
        <div><button class="btn" onclick={() => api.quit()}>{tr('Kilépés a programból', 'Quit the app')}</button></div>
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
  /* Floating feedback: it does not push the content down when saving. */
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
