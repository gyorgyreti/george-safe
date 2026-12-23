// Perecix Safe Chrome-bővítmény – háttérszkript.
//
// Az asztali apphoz a Chrome natív üzenetküldésén keresztül kapcsolódik (a „híd” programon át).
// Jelszót nem tárol: a kitöltéshez mindig az apptól kéri le, és csak annak a keretnek adja át,
// amelynek a címére a bejegyzés szabálya illik (ezt az app is ellenőrzi).

const HOST = 'hu.gyorgyreti.georgesafe';
const SITE_RE = /^https?:\/\//i;

/** not_installed | not_running | not_paired | disabled | no_vault | locked | unlocked */
let state = 'not_running';
let settings = { inline_popup: true, launch_auto: false };
let port = null;
let nextId = 1;
const pending = new Map();
let helloPromise = null;

// Az app nyelve; amíg nem kapcsolódott, a legutóbbi, annak híján a böngészőé.
let lang = chrome.i18n.getUILanguage().startsWith('hu') ? 'hu' : 'en';
const langLoaded = chrome.storage.local.get('lang').then((o) => {
  if (o.lang) lang = o.lang;
});
const tr = (hu, en) => (lang === 'hu' ? hu : en);

function setLang(l) {
  if (l !== 'hu' && l !== 'en') return;
  lang = l;
  // A bővítmény nyitott oldalai a tároló változására töltődnek újra (common.js).
  chrome.storage.local.set({ lang: l });
}

// Rövid életű adatok (a service worker újraindulásakor elvesznek, ez így rendben van).
const tokens = new Map(); // felugró ablak / mentési sáv → { tabId, frameId, url, kind, ... }
const captures = new Map(); // tabId → { url, username, password, at }
const matchCache = new Map(); // url → { at, value }

// ---------------------------------------------------------------------------
// Kapcsolat az appal
// ---------------------------------------------------------------------------

function setState(s) {
  if (s === state) return;
  state = s;
  matchCache.clear();
  refreshAllBadges();
  broadcast({ type: 'gs-state', state });
}

let lastDrop = 0;

function connect() {
  // Ha az app épp kilépett (pl. frissít), ne indíttassuk újra a hidat minden oldalváltozásra.
  if (state === 'not_running' && Date.now() - lastDrop < 3000) return;
  try {
    port = chrome.runtime.connectNative(HOST);
  } catch (e) {
    port = null;
    setState('not_installed');
    return;
  }
  port.onMessage.addListener(onNative);
  port.onDisconnect.addListener(() => {
    const err = chrome.runtime.lastError?.message || '';
    port = null;
    helloPromise = null;
    lastDrop = Date.now();
    const s = /not found|forbidden/i.test(err) ? 'not_installed' : 'not_running';
    for (const [, p] of pending) p.reject(new Error(s));
    pending.clear();
    setState(s);
  });
}

function onNative(msg) {
  if (msg && msg.event) {
    switch (msg.event) {
      case 'locked':
        setState('locked');
        break;
      case 'unlocked':
        setState('unlocked');
        break;
      case 'changed':
        matchCache.clear();
        refreshAllBadges();
        broadcast({ type: 'gs-changed' });
        break;
      case 'language':
        setLang(msg.lang);
        refreshAllBadges();
        break;
      case 'disconnected':
        helloPromise = null;
        setState('not_running');
        break;
      case 'unpaired':
      case 'disabled':
        helloPromise = null;
        setState(msg.event === 'disabled' ? 'disabled' : 'not_paired');
        break;
    }
    return;
  }
  const p = pending.get(msg?.id);
  if (!p) return;
  pending.delete(msg.id);
  clearTimeout(p.timer);
  if (msg.error) p.reject(new Error(msg.error));
  else p.resolve(msg);
}

function raw(type, data = {}, timeout = 15000) {
  if (!port) connect();
  if (!port) return Promise.reject(new Error(state));
  const id = nextId++;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error('timeout'));
    }, timeout);
    pending.set(id, { resolve, reject, timer });
    try {
      port.postMessage({ id, type, ...data });
    } catch (e) {
      pending.delete(id);
      clearTimeout(timer);
      reject(new Error('not_running'));
    }
  });
}

async function pairKey() {
  const { pairKey } = await chrome.storage.local.get('pairKey');
  if (pairKey) return pairKey;
  const b = crypto.getRandomValues(new Uint8Array(32));
  const k = Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
  await chrome.storage.local.set({ pairKey: k });
  return k;
}

function applyStatus(r) {
  settings = { inline_popup: r.inline_popup !== false, launch_auto: !!r.launch_auto };
  chrome.storage.local.set({ launchAuto: settings.launch_auto });
  setLang(r.lang);
  maybeReload(r.version);
  setState(r.paired === false ? 'not_paired' : r.state || 'locked');
}

/** Az app új verziója a bővítmény fájljait is lecserélte: egyszer újratöltjük magunkat. */
async function maybeReload(version) {
  const mine = chrome.runtime.getManifest().version;
  if (!version || version === mine) return;
  const { reloadedFor } = await chrome.storage.session.get('reloadedFor');
  if (reloadedFor === version) return;
  await chrome.storage.session.set({ reloadedFor: version });
  chrome.runtime.reload();
}

/** Kapcsolódás és bemutatkozás (párosítás nélkül). */
function hello() {
  if (!helloPromise) {
    helloPromise = (async () => {
      try {
        const r = await raw('hello', { key: await pairKey(), browser: 'Chrome', pair: false });
        applyStatus(r);
      } catch (e) {
        helloPromise = null;
        const m = e.message;
        setState(m === 'disabled' ? 'disabled' : m === 'not_installed' ? 'not_installed' : 'not_running');
      }
    })();
  }
  return helloPromise;
}

/** Kérés az apphoz; előtte bemutatkozik, ha kell. */
async function request(type, data = {}, timeout) {
  await hello();
  try {
    return await raw(type, data, timeout);
  } catch (e) {
    const m = e.message;
    if (m === 'not_paired' || m === 'disabled' || m === 'not_running') {
      helloPromise = null;
      setState(m);
    } else if (m === 'locked') {
      setState('locked');
    }
    throw e;
  }
}

async function pair() {
  const r = await raw('hello', { key: await pairKey(), browser: 'Chrome', pair: true }, 180000);
  helloPromise = Promise.resolve();
  applyStatus(r);
  return r;
}

async function launch() {
  const r = await raw('launch', { lang }, 40000);
  helloPromise = null;
  await hello();
  return r;
}

// ---------------------------------------------------------------------------
// Egyezés, ikonszám
// ---------------------------------------------------------------------------

function siteOf(url) {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
}

function pageKey(url) {
  try {
    const u = new URL(url);
    return u.origin + u.pathname.replace(/\/$/, '');
  } catch {
    return url;
  }
}

async function match(url) {
  if (!SITE_RE.test(url || '')) return { state, entries: [] };
  await hello();
  if (state !== 'unlocked') return { state, entries: [] };
  const c = matchCache.get(url);
  if (c && Date.now() - c.at < 3000) return c.value;
  try {
    const r = await request('match', { url });
    const value = { state: r.state, entries: r.entries || [], excluded: !!r.excluded, never_save: !!r.never_save };
    matchCache.set(url, { at: Date.now(), value });
    return value;
  } catch (e) {
    return { state, entries: [] };
  }
}

async function setBadge(tabId, url) {
  await langLoaded;
  const grey = state === 'not_running' || state === 'not_installed' || state === 'disabled';
  try {
    await chrome.action.setIcon({ tabId, path: grey ? GREY_ICONS : ICONS });
  } catch {}
  let text = '';
  let title = 'Perecix Safe';
  let color = '#4E7364';
  if (state === 'locked') {
    text = '•';
    color = '#B45309';
    title = tr('Perecix Safe – zárolva', 'Perecix Safe – locked');
  } else if (grey) {
    title = state === 'not_installed' || state === 'disabled' ? tr('Perecix Safe – kapcsold be a Böngésző beállítást az appban', 'Perecix Safe – turn on the Browser setting in the app') : tr('Perecix Safe – az app nem fut', 'Perecix Safe – the app is not running');
  } else if (state === 'not_paired') {
    text = '?';
    color = '#B45309';
    title = tr('Perecix Safe – párosítás szükséges', 'Perecix Safe – pairing needed');
  } else if (state === 'unlocked' && SITE_RE.test(url || '')) {
    const m = await match(url);
    if (m.entries.length) {
      text = String(m.entries.length);
      title = tr(`Perecix Safe – ${m.entries.length} bejegyzés illik erre az oldalra`, `Perecix Safe – ${m.entries.length} matching ${m.entries.length === 1 ? 'entry' : 'entries'} for this site`);
    }
  }
  try {
    await chrome.action.setBadgeText({ tabId, text });
    await chrome.action.setBadgeBackgroundColor({ tabId, color });
    await chrome.action.setTitle({ tabId, title });
  } catch {}
}

const ICONS = { 16: 'icons/16.png', 32: 'icons/32.png', 48: 'icons/48.png', 128: 'icons/128.png' };
const GREY_ICONS = { 16: 'icons/16-grey.png', 32: 'icons/32-grey.png', 48: 'icons/48-grey.png', 128: 'icons/128-grey.png' };

async function refreshAllBadges() {
  try {
    const tabs = await chrome.tabs.query({ active: true });
    for (const t of tabs) setBadge(t.id, t.url);
  } catch {}
}

chrome.tabs.onActivated.addListener(({ tabId }) => chrome.tabs.get(tabId).then((t) => setBadge(tabId, t.url)).catch(() => {}));
chrome.tabs.onUpdated.addListener((tabId, info, tab) => {
  if (info.status === 'complete' || info.url) setBadge(tabId, tab.url);
});
chrome.tabs.onRemoved.addListener((tabId) => captures.delete(tabId));

function broadcast(msg) {
  chrome.tabs.query({}).then((tabs) => {
    for (const t of tabs) if (SITE_RE.test(t.url || '')) chrome.tabs.sendMessage(t.id, msg).catch(() => {});
  });
  chrome.runtime.sendMessage(msg).catch(() => {});
}

// ---------------------------------------------------------------------------
// Automatikus kitöltés és belépés
// ---------------------------------------------------------------------------

/** Automatikusan csak a fő keretben vagy az azzal azonos eredetű keretben töltünk ki. */
function frameTrusted(sender) {
  if (sender.frameId === 0) return true;
  try {
    return new URL(sender.url).origin === new URL(sender.tab.url).origin;
  } catch {
    return false;
  }
}

async function sha(text) {
  const d = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
  return Array.from(new Uint8Array(d), (x) => x.toString(16).padStart(2, '0')).join('');
}

/** Az oldalak, ahol már volt automatikus kitöltés (lenyomatként), hogy zárt appnál is tudjuk, érdemes-e elindítani. */
async function rememberAutoPage(url) {
  const h = await sha((await pairKey()) + pageKey(url));
  const { autoPages = [] } = await chrome.storage.local.get('autoPages');
  if (!autoPages.includes(h)) {
    autoPages.push(h);
    await chrome.storage.local.set({ autoPages: autoPages.slice(-500) });
  }
}

async function isAutoPage(url) {
  const h = await sha((await pairKey()) + pageKey(url));
  const { autoPages = [] } = await chrome.storage.local.get('autoPages');
  return autoPages.includes(h);
}

/** Hurok elleni védelem: egy percen belül ugyanarra az oldalra nem lépünk be újra. */
async function autologinAllowed(tabId, url, stage = '') {
  const k = `al:${tabId}:${pageKey(url)}:${stage}`;
  const o = await chrome.storage.session.get(k);
  const last = o[k] || 0;
  if (Date.now() - last < 60000) return false;
  await chrome.storage.session.set({ [k]: Date.now() });
  return true;
}

async function fillFor(sender, entry, opts = {}) {
  const url = sender.url;
  const r = await request('fill', { entry, url });
  const creds = { username: r.username, password: r.password, totp: r.totp };
  let submit = false;
  let failed = false;
  if (opts.auto) {
    rememberAutoPage(url);
    if (opts.autologin) {
      submit = await autologinAllowed(sender.tab.id, url, opts.stage);
      failed = !submit;
    }
  }
  return { ok: true, creds, submit, failed };
}

/** Több illeszkedő bejegyzésnél a legutóbb választott az oldalon. */
async function rememberChoice(url, entry) {
  await chrome.storage.local.set({ ['choice:' + (await sha(pageKey(url)))]: entry });
}
async function lastChoice(url) {
  const k = 'choice:' + (await sha(pageKey(url)));
  return (await chrome.storage.local.get(k))[k];
}

// ---------------------------------------------------------------------------
// Üzenetek a tartalomszkripttől, a felugró ablaktól, a mentési sávtól és a paneltől
// ---------------------------------------------------------------------------

function newToken(data) {
  const t = crypto.randomUUID();
  tokens.set(t, { ...data, at: Date.now() });
  if (tokens.size > 200) tokens.delete(tokens.keys().next().value);
  return t;
}

async function activeTab() {
  const [t] = await chrome.tabs.query({ active: true, currentWindow: true });
  return t;
}

const handlers = {
  // --- tartalomszkript ---
  async scan(m, sender) {
    if (!sender.tab) return {};
    const url = sender.url;
    await hello();
    if (state === 'not_running' && (await chrome.storage.local.get('launchAuto')).launchAuto && (await isAutoPage(url))) {
      try {
        await launch();
      } catch {}
    }
    const r = await match(url);
    const trusted = frameTrusted(sender);
    let auto = null;
    if (trusted && !r.excluded) {
      const autos = r.entries.filter((e) => e.auto);
      if (autos.length === 1) auto = autos[0];
      // Több fiók: ugyanabban a belépésben (pl. a jelszó lépésénél) a már választottal megyünk tovább,
      // különben a mezőnél választót mutatunk.
      else if (autos.length > 1) auto = autos.find((e) => e.id === m.prefer) || null;
    }
    const choose = !auto && trusted && !r.excluded && r.entries.filter((e) => e.auto).length > 1;
    return { state, entries: r.entries, excluded: !!r.excluded, inline_popup: settings.inline_popup, auto: auto && { id: auto.id, autologin: auto.autologin }, choose };
  },
  async autofill(m, sender) {
    return fillFor(sender, m.entry, { auto: true, autologin: !!m.autologin, stage: String(m.stage || '').slice(0, 8) });
  },
  async capture(m, sender) {
    if (!sender.tab || !m.password) return {};
    captures.set(sender.tab.id, { url: sender.url, username: m.username || '', password: m.password, at: Date.now() });
    return { ok: true };
  },
  async pendingSave(m, sender) {
    if (!sender.tab || sender.frameId !== 0) return {};
    const c = captures.get(sender.tab.id);
    if (!c || Date.now() - c.at > 120000) return {};
    // Csak ugyanazon az oldalon (vagy ugyanannak a webhelynek egy másik oldalán) ajánljuk fel.
    if (siteOf(c.url) !== siteOf(sender.url) && siteOf(c.url) !== siteOf(sender.tab.url)) return {};
    let check;
    try {
      check = await request('check_save', { url: c.url, username: c.username, password: c.password });
    } catch (e) {
      if (e.message !== 'locked') return {};
      check = { action: 'locked' };
    }
    if (check.action === 'none') {
      captures.delete(sender.tab.id);
      return {};
    }
    captures.delete(sender.tab.id);
    const token = newToken({ kind: 'save', tabId: sender.tab.id, frameId: 0, ...c, check });
    return { token };
  },
  async inlineOpen(m, sender) {
    if (!sender.tab) return {};
    const trusted = frameTrusted(sender);
    const chooser = !!m.chooser && trusted;
    const token = newToken({ kind: 'inline', field: m.field, tabId: sender.tab.id, frameId: sender.frameId, url: sender.url, trusted, chooser, stage: String(m.stage || '').slice(0, 8) });
    return { token };
  },
  async generated(m, sender) {
    // A generált jelszó az űrlap elküldésekor úgyis jön; itt csak előre megjegyezzük.
    if (sender.tab && m.password) captures.set(sender.tab.id, { url: sender.url, username: m.username || '', password: m.password, at: Date.now() });
    return { ok: true };
  },

  // --- felugró ablak a mezőnél ---
  async inlineInfo(m) {
    const t = tokens.get(m.token);
    if (!t) return { error: 'gone' };
    await hello();
    const r = await match(t.url);
    let entries = r.entries;
    if (t.field === 'otp') entries = entries.filter((e) => e.has_totp);
    if (t.chooser) {
      // Automatikus kitöltésre beállított fiókok, elöl a legutóbb választott.
      const c = await lastChoice(t.url);
      entries = entries.filter((e) => e.auto).sort((a, b) => (b.id === c) - (a.id === c));
    }
    return { state, field: t.field, site: siteOf(t.url), entries, excluded: !!r.excluded, chooser: !!t.chooser };
  },
  async inlinePick(m) {
    const t = tokens.get(m.token);
    if (!t) return { error: 'gone' };
    let opts = {};
    if (t.chooser) {
      // A választóból indított kitöltés úgy folytatódik, mint az automatikus (belépéssel, ha be van állítva).
      const e = (await match(t.url)).entries.find((x) => x.id === m.entry);
      opts = { auto: true, autologin: !!e?.autologin, stage: t.stage };
    }
    const res = await fillFor({ url: t.url, tab: { id: t.tabId }, frameId: t.frameId }, m.entry, opts);
    await rememberChoice(t.url, m.entry);
    tokens.delete(m.token);
    await chrome.tabs.sendMessage(t.tabId, { type: 'gs-fill', creds: res.creds, only: t.field === 'otp' ? 'otp' : null, entry: m.entry, submit: !!res.submit }, { frameId: t.frameId });
    return { ok: true };
  },
  async inlineGenerate(m) {
    const t = tokens.get(m.token);
    if (!t) return { error: 'gone' };
    const r = await request('generate');
    await chrome.tabs.sendMessage(t.tabId, { type: 'gs-generated', password: r.password }, { frameId: t.frameId });
    return { ok: true };
  },
  async inlineResize(m) {
    const t = tokens.get(m.token);
    if (t) chrome.tabs.sendMessage(t.tabId, { type: 'gs-inline-size', height: m.height }, { frameId: t.frameId }).catch(() => {});
    return {};
  },
  async inlineClose(m) {
    const t = tokens.get(m.token);
    if (t) chrome.tabs.sendMessage(t.tabId, { type: 'gs-inline-close', focus: !!m.focus }, { frameId: t.frameId }).catch(() => {});
    return {};
  },
  async inlineExclude(m) {
    const t = tokens.get(m.token);
    if (!t) return {};
    await request('exclude', { url: t.url });
    matchCache.clear();
    chrome.tabs.sendMessage(t.tabId, { type: 'gs-inline-close' }, { frameId: t.frameId }).catch(() => {});
    return { ok: true };
  },

  // --- mentési sáv ---
  async saveInfo(m) {
    const t = tokens.get(m.token);
    if (!t || t.kind !== 'save') return { error: 'gone' };
    if (t.check.action === 'locked' && state === 'unlocked') {
      try {
        t.check = await request('check_save', { url: t.url, username: t.username, password: t.password });
      } catch {}
    }
    return { state, action: t.check.action, title: t.check.title || siteOf(t.url), username: t.username, site: siteOf(t.url) };
  },
  async saveResize(m) {
    const t = tokens.get(m.token);
    if (t) chrome.tabs.sendMessage(t.tabId, { type: 'gs-savebar-size', height: m.height }, { frameId: 0 }).catch(() => {});
    return {};
  },
  async saveDo(m) {
    const t = tokens.get(m.token);
    if (!t || t.kind !== 'save') return { error: 'gone' };
    if (m.what === 'never') {
      await request('never_save', { url: t.url });
    } else if (m.what === 'save') {
      await request('save', { url: t.url, username: t.username, password: t.password, entry: t.check.action === 'update' ? t.check.entry : '' });
      matchCache.clear();
      setBadge(t.tabId, t.url);
    }
    tokens.delete(m.token);
    chrome.tabs.sendMessage(t.tabId, { type: 'gs-savebar-close' }, { frameId: 0 }).catch(() => {});
    return { ok: true };
  },

  // --- mindenki ---
  async status() {
    await hello();
    return { state, settings };
  },
  async launch() {
    await launch();
    return { state };
  },
  async pair() {
    await pair();
    return { state };
  },
  async unlock() {
    await request('unlock');
    return { ok: true };
  },

  // --- panel (az ikonra kattintva) ---
  async popupInfo() {
    const tab = await activeTab();
    await hello();
    const url = tab?.url || '';
    const web = SITE_RE.test(url);
    const r = web ? await match(url) : { entries: [] };
    return { state, url: web ? url : '', site: web ? siteOf(url) : '', entries: r.entries, excluded: !!r.excluded };
  },
  async popupFill(m) {
    const tab = await activeTab();
    const res = await fillFor({ url: tab.url, tab, frameId: 0 }, m.entry, {});
    await rememberChoice(tab.url, m.entry);
    await chrome.tabs.sendMessage(tab.id, { type: 'gs-fill', creds: res.creds }, { frameId: 0 });
    return { ok: true };
  },
  async search(m) {
    const r = await request('search', { query: m.query || '' });
    return { entries: r.entries || [] };
  },
  async copy(m) {
    const r = await request('copy', { entry: m.entry, field: m.field });
    return { ok: true, clear_after: r.clear_after };
  },
  async openEntry(m) {
    const tab = await activeTab();
    await request('open', { entry: m.entry || '', url: m.entry ? '' : tab?.url || '' });
    return { ok: true };
  },
  async exclude() {
    const tab = await activeTab();
    await request('exclude', { url: tab.url });
    matchCache.clear();
    setBadge(tab.id, tab.url);
    return { ok: true };
  },
};

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  const h = msg && handlers[msg.type];
  if (!h) return false;
  // Csak a saját oldalaink és a tartalomszkriptjeink üzennek ide; a kitöltő kéréseknél a
  // cím mindig a Chrome által adott keretcím, nem az oldal állítása.
  if (sender.id !== chrome.runtime.id) return false;
  Promise.resolve(h(msg, sender))
    .then((r) => reply(r || {}))
    .catch((e) => reply({ error: e?.message || String(e) }));
  return true;
});

chrome.runtime.onStartup.addListener(() => hello());
chrome.runtime.onInstalled.addListener(() => hello());
hello();
