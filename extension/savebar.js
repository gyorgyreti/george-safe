// Mentési sáv: felajánlja az új vagy megváltozott jelszó mentését.
import { bg, el, stateBlock } from './common.js';

const token = location.hash.slice(1);
const root = document.getElementById('root');

async function act(what) {
  const r = await bg({ type: 'saveDo', token, what });
  if (r.error) root.append(el('div', { class: 'error', text: r.error === 'locked' ? 'A széf zárolva van.' : r.error }));
}

async function render() {
  const info = await bg({ type: 'saveInfo', token });
  root.replaceChildren();
  if (info.error) return act('close');
  const update = info.action === 'update';
  root.append(
    el(
      'div',
      { class: 'head' },
      el('img', { class: 'logo', src: 'logo.svg', alt: '' }),
      update ? 'Frissítsem a jelszót?' : 'Mentsem a jelszót?',
      el('span', { class: 'spacer' }),
      el('button', { class: 'link', text: '✕', title: 'Most nem', 'aria-label': 'Most nem', onclick: () => act('close') }),
    ),
  );
  root.append(el('div', { class: 'msg', text: update ? `${info.title}${info.username ? ` (${info.username})` : ''}: új jelszó ezen az oldalon.` : `${info.site}${info.username ? ` – ${info.username}` : ''}` }));
  if (info.state !== 'unlocked') {
    stateBlock(info.state, render, root);
    return;
  }
  root.append(
    el(
      'div',
      { class: 'actions' },
      el('button', { class: 'btn primary', text: update ? 'Frissítés' : 'Mentés', onclick: () => act('save') }),
      el('button', { class: 'btn', text: 'Most nem', onclick: () => act('close') }),
      update ? null : el('button', { class: 'btn', text: 'Soha ezen az oldalon', onclick: () => act('never') }),
    ),
  );
}

new ResizeObserver(() => bg({ type: 'saveResize', token, height: Math.ceil(root.getBoundingClientRect().height) + 10 })).observe(root);
chrome.runtime.onMessage.addListener((m) => {
  if (m?.type === 'gs-state') render();
});
render();
