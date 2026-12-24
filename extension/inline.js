// The popup next to the field (in the extension's own frame, the page can't see it).
import { bg, brand, el, entryRow, stateBlock, tr } from './common.js';

const token = location.hash.slice(1);
const root = document.getElementById('root');

function resize() {
  bg({ type: 'inlineResize', token, height: Math.ceil(root.getBoundingClientRect().height) + 10 });
}

async function render() {
  const info = await bg({ type: 'inlineInfo', token });
  root.replaceChildren();
  if (info.error) {
    bg({ type: 'inlineClose', token });
    return;
  }
  root.append(
    el('div', { class: 'head' }, brand(), el('span', { class: 'site', text: info.site })),
  );
  if (info.state !== 'unlocked') {
    stateBlock(info.state, render, root);
  } else {
    const list = el('div', { class: 'list' });
    for (const e of info.entries) {
      list.append(
        entryRow(e, async () => {
          const r = await bg({ type: 'inlinePick', token, entry: e.id });
          if (r.error) showError(r.error);
        }, info.field === 'otp' ? el('span', { class: 'user', text: tr('2FA-kód', '2FA code') }) : null),
      );
    }
    if (info.entries.length) {
      if (info.chooser) root.append(el('div', { class: 'ask', text: tr('Melyik fiókkal lépjek be?', 'Which account do you want to sign in with?') }));
      root.append(list);
      if (info.chooser) countdown(info.entries[0]);
    }
    if (info.field === 'new') {
      root.append(
        el('div', { class: 'actions' }, el('button', { class: 'btn primary', text: tr('Erős jelszó generálása', 'Generate a strong password'), onclick: () => bg({ type: 'inlineGenerate', token }).then((r) => r.error && showError(r.error)) })),
      );
    }
    if (!info.entries.length && info.field !== 'new') {
      // It turned out after unlocking that no entry matches this page: there is nothing to show.
      bg({ type: 'inlineClose', token, focus: true });
      return;
    }
    root.append(
      el('div', { class: 'foot' }, el('button', { class: 'link', text: tr('Ne mutasd ezen az oldalon', 'Don\'t show on this site'), onclick: () => bg({ type: 'inlineExclude', token }) }), el('button', { class: 'link', text: tr('Bezárás', 'Close'), onclick: () => bg({ type: 'inlineClose', token, focus: true }) })),
    );
  }
  resize();
}

// Chooser: if you do not choose within 10 s, it goes on with the first account. Any
// action in the chooser (click, key, mouse) stops the countdown.
let tick = null;
let stopped = false;
function countdown(first) {
  clearInterval(tick);
  if (stopped) return;
  let left = 10;
  const line = el('div', { class: 'muted small countdown' });
  const show = () => (line.textContent = tr(`${left} mp múlva: ${first.title}`, `In ${left} s: ${first.title}`));
  show();
  root.append(line);
  const stop = () => {
    clearInterval(tick);
    tick = null;
    stopped = true;
    line.textContent = tr('Válassz a listából.', 'Choose from the list.');
    for (const t of ['pointerdown', 'keydown', 'pointermove']) removeEventListener(t, stop, true);
  };
  for (const t of ['pointerdown', 'keydown', 'pointermove']) addEventListener(t, stop, true);
  tick = setInterval(async () => {
    left -= 1;
    if (left > 0) return show();
    clearInterval(tick);
    tick = null;
    const r = await bg({ type: 'inlinePick', token, entry: first.id });
    if (r.error && r.error !== 'gone') showError(r.error);
  }, 1000);
}

function showError(t) {
  root.append(el('div', { class: 'error', text: t }));
  resize();
}

// Keyboard: arrows move between the rows, Esc closes.
addEventListener('keydown', (ev) => {
  const items = Array.from(root.querySelectorAll('button'));
  const i = items.indexOf(document.activeElement);
  if (ev.key === 'ArrowDown') {
    ev.preventDefault();
    items[Math.min(items.length - 1, i + 1)]?.focus();
  } else if (ev.key === 'ArrowUp') {
    ev.preventDefault();
    if (i <= 0) bg({ type: 'inlineClose', token, focus: true });
    else items[i - 1]?.focus();
  } else if (ev.key === 'Escape') {
    bg({ type: 'inlineClose', token, focus: true });
  }
});
addEventListener('message', (ev) => {
  if (ev.data === 'gs-focus') root.querySelector('button')?.focus();
});
chrome.runtime.onMessage.addListener((m) => {
  if (m?.type === 'gs-state' || m?.type === 'gs-changed') render();
});
new ResizeObserver(resize).observe(root);
render();
