// The panel that opens when the extension's icon is clicked.
import { bg, brand, el, entryRow, stateBlock, tr } from './common.js';

const root = document.getElementById('root');
let note = null;

function flash(t) {
  if (!note) return;
  note.textContent = t;
  setTimeout(() => note && note.textContent === t && (note.textContent = ''), 3000);
}

async function copy(e, field) {
  const r = await bg({ type: 'copy', entry: e.id, field });
  if (r.error) return flash(r.error);
  const what = { username: tr('A felhasználónév', 'Username'), password: tr('A jelszó', 'Password'), totp: tr('A 2FA-kód', '2FA code') }[field];
  flash(r.clear_after ? tr(`${what} a vágólapon, ${r.clear_after} mp múlva törlődik.`, `${what} copied, clears in ${r.clear_after} s.`) : tr(`${what} a vágólapon.`, `${what} copied.`));
}

function tools(e, canFill) {
  return el(
    'span',
    { class: 'tools' },
    canFill ? el('button', { class: 'btn small primary', text: tr('Kitöltés', 'Fill in'), title: tr('Kitöltés ezen az oldalon', 'Fill in on this page'), onclick: (ev) => (ev.stopPropagation(), fillIt(e)) }) : null,
    e.username ? el('button', { class: 'btn small', text: tr('Név', 'User'), title: tr('Felhasználónév másolása', 'Copy username'), onclick: (ev) => (ev.stopPropagation(), copy(e, 'username')) }) : null,
    el('button', { class: 'btn small', text: tr('Jelszó', 'Password'), title: tr('Jelszó másolása', 'Copy password'), onclick: (ev) => (ev.stopPropagation(), copy(e, 'password')) }),
    e.has_totp ? el('button', { class: 'btn small', text: '2FA', title: tr('2FA-kód másolása', 'Copy 2FA code'), onclick: (ev) => (ev.stopPropagation(), copy(e, 'totp')) }) : null,
  );
}

async function fillIt(e) {
  const r = await bg({ type: 'popupFill', entry: e.id });
  if (r.error) flash(r.error);
  else window.close();
}

function rows(list, canFill) {
  const box = el('div', { class: 'list' });
  for (const e of list) {
    const row = el('div', { class: 'row' }, entryRow(e, () => (canFill ? fillIt(e) : bg({ type: 'openEntry', entry: e.id }))), tools(e, canFill));
    box.append(row);
  }
  return box;
}

async function render() {
  const info = await bg({ type: 'popupInfo' });
  root.replaceChildren();
  root.append(el('div', { class: 'head' }, brand(), el('span', { class: 'site', text: info.site || '' })));
  if (info.error) {
    root.append(el('div', { class: 'error', text: info.error }));
    return;
  }
  if (info.state !== 'unlocked') {
    stateBlock(info.state, render, root);
    return;
  }

  const results = el('div');
  const input = el('input', { type: 'search', placeholder: tr('Keresés a széfben…', 'Search the vault…'), 'aria-label': tr('Keresés', 'Search') });
  let t;
  input.addEventListener('input', () => {
    clearTimeout(t);
    t = setTimeout(async () => {
      const q = input.value.trim();
      results.replaceChildren();
      if (!q) return;
      const r = await bg({ type: 'search', query: q });
      if (r.error) return flash(r.error);
      results.append(el('div', { class: 'sec', text: tr('Találatok', 'Results') }), r.entries.length ? rows(r.entries, false) : el('div', { class: 'msg', text: tr('Nincs találat.', 'No results.') }));
    }, 150);
  });
  root.append(el('div', { class: 'search' }, input), results);

  if (info.site) {
    root.append(el('div', { class: 'sec', text: tr('Ehhez az oldalhoz', 'For this site') }));
    if (info.excluded) root.append(el('div', { class: 'msg', text: tr('Ez az oldal ki van zárva (a Perecix Safe beállításaiban visszaveheted).', 'This site is excluded (you can change this in the Perecix Safe settings).') }));
    else if (info.entries.length) root.append(rows(info.entries, true));
    else root.append(el('div', { class: 'msg', text: tr('Nincs illeszkedő bejegyzés.', 'No matching entry.') }));
  }
  note = el('div', { class: 'note', role: 'status' });
  root.append(note);
  const acts = el('div', { class: 'foot' });
  if (info.site) {
    acts.append(el('button', { class: 'link', text: tr('Új bejegyzés ehhez az oldalhoz', 'New entry for this site'), onclick: () => bg({ type: 'openEntry' }).then(() => window.close()) }));
    if (!info.excluded) acts.append(el('button', { class: 'link', text: tr('Oldal kizárása', 'Exclude site'), onclick: () => bg({ type: 'exclude' }).then(render) }));
  } else {
    acts.append(el('button', { class: 'link', text: tr('Perecix Safe megnyitása', 'Open Perecix Safe'), onclick: () => bg({ type: 'unlock' }).then(() => window.close()) }));
  }
  root.append(acts);
  input.focus();
}

chrome.runtime.onMessage.addListener((m) => {
  if (m?.type === 'gs-state') render();
});
render();
