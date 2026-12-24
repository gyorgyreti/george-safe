// Shared helpers for the extension's own pages.
export const bg = (msg) => chrome.runtime.sendMessage(msg).then((r) => r || {}, (e) => ({ error: String(e?.message || e) }));

// The extension speaks the app's language: the app tells it when connecting, the background script stores it.
// Until it has connected, the browser's language decides. Every text: tr('Hungarian', 'English').
const { lang } = await chrome.storage.local.get('lang');
const isHu = (lang || chrome.i18n.getUILanguage()).startsWith('hu');
export const tr = (hu, en) => (isHu ? hu : en);
document.documentElement.lang = isHu ? 'hu' : 'en';
chrome.storage.onChanged.addListener((c) => {
  if (c.lang && c.lang.newValue?.startsWith('hu') !== isHu) location.reload();
});

const COLORS = ['#0F766E', '#1D4ED8', '#B45309', '#334155', '#B91C1C', '#4338CA', '#047857', '#6D28D9', '#BE185D'];
export function colorFor(e) {
  if (e.color) return e.color;
  let h = 0;
  for (const c of e.title || '?') h = (h * 31 + c.codePointAt(0)) >>> 0;
  return COLORS[h % COLORS.length];
}

/** Creates an element; the text always goes in as textContent. */
export function el(tag, props = {}, ...children) {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === 'class') n.className = v;
    else if (k === 'text') n.textContent = v;
    else if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) n.setAttribute(k, v === true ? '' : v);
  }
  for (const c of children.flat()) if (c != null && c !== false) n.append(c);
  return n;
}

/** The padlock and the wordmark as one logo. */
export function brand() {
  return el('span', { class: 'brand' }, el('img', { src: 'logo.svg', alt: '' }), el('span', {}, 'Perecix ', el('span', { class: 'app', text: 'Safe' })));
}

export function entryRow(e, onClick, extra) {
  return el(
    'button',
    { class: 'item', onclick: onClick, title: e.username ? `${e.title} – ${e.username}` : e.title },
    el('span', { class: 'dot', style: `background:${colorFor(e)}`, text: (e.title || '?').trim().charAt(0).toUpperCase() }),
    el('span', { class: 'txt' }, el('div', { class: 'title', text: e.title }), e.username ? el('div', { class: 'user', text: e.username }) : null),
    extra || null,
  );
}

/** Message and button by the app's state. Returns true if the vault is unlocked. */
export function stateBlock(state, refresh, root) {
  const msgs = {
    not_installed: tr('Kapcsold be a Perecix Safe beállításaiban a Böngésző oldalon a Chrome-bővítményt.', 'Turn on the Chrome extension on the Browser page of the Perecix Safe settings.'),
    disabled: tr('A Chrome-bővítmény ki van kapcsolva a Perecix Safe beállításaiban (Böngésző).', 'The Chrome extension is turned off in the Perecix Safe settings (Browser).'),
    not_running: tr('A Perecix Safe nem fut ezen a gépen.', 'Perecix Safe is not running on this computer.'),
    not_paired: tr('A bővítményt párosítani kell a Perecix Safe-fel.', 'The extension needs to be paired with Perecix Safe.'),
    locked: tr('A széf zárolva van.', 'The vault is locked.'),
    no_vault: tr('Még nincs széf: hozd létre a Perecix Safe-ben.', 'There is no vault yet. Create one in Perecix Safe.'),
  };
  const btns = {
    not_running: [tr('Perecix Safe indítása', 'Start Perecix Safe'), 'launch'],
    not_paired: [tr('Párosítás', 'Pair'), 'pair'],
    locked: [tr('Feloldás', 'Unlock'), 'unlock'],
    no_vault: [tr('Perecix Safe megnyitása', 'Open Perecix Safe'), 'unlock'],
  };
  const err = el('div', { class: 'error' });
  root.append(el('div', { class: 'msg', text: msgs[state] || tr('Kapcsolódás…', 'Connecting…') }));
  const b = btns[state];
  if (b) {
    const btn = el('button', {
      class: 'btn primary',
      text: b[0],
      onclick: async () => {
        btn.disabled = true;
        btn.textContent = state === 'not_paired' ? tr('Engedélyezd az appban…', 'Allow it in the app…') : state === 'not_running' ? tr('Indítás…', 'Starting…') : tr('Megnyitva az appban…', 'Opened in the app…');
        const r = await bg({ type: b[1] });
        if (r.error) {
          err.textContent = r.error === 'not_running' ? tr('Az app nem érhető el.', 'Can\'t reach the app.') : r.error;
          btn.disabled = false;
          btn.textContent = b[0];
        } else refresh();
      },
    });
    root.append(el('div', { class: 'actions' }, btn), err);
  }
}
