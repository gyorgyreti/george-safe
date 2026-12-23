// Mentési sáv: felajánlja az új vagy megváltozott jelszó mentését.
import { bg, el, stateBlock, tr } from './common.js';

const token = location.hash.slice(1);
const root = document.getElementById('root');

async function act(what) {
  const r = await bg({ type: 'saveDo', token, what });
  if (r.error) root.append(el('div', { class: 'error', text: r.error === 'locked' ? tr('A széf zárolva van.', 'The vault is locked.') : r.error }));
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
      update ? tr('Frissítsem a jelszót?', 'Update the password?') : tr('Mentsem a jelszót?', 'Save the password?'),
      el('span', { class: 'spacer' }),
      el('button', { class: 'link', text: '✕', title: tr('Most nem', 'Not now'), 'aria-label': tr('Most nem', 'Not now'), onclick: () => act('close') }),
    ),
  );
  root.append(el('div', { class: 'msg', text: update ? `${info.title}${info.username ? ` (${info.username})` : ''}: ${tr('új jelszó ezen az oldalon.', 'new password on this site.')}` : `${info.site}${info.username ? ` – ${info.username}` : ''}` }));
  if (info.state !== 'unlocked') {
    stateBlock(info.state, render, root);
    return;
  }
  root.append(
    el(
      'div',
      { class: 'actions' },
      el('button', { class: 'btn primary', text: update ? tr('Frissítés', 'Update') : tr('Mentés', 'Save'), onclick: () => act('save') }),
      el('button', { class: 'btn', text: tr('Most nem', 'Not now'), onclick: () => act('close') }),
      update ? null : el('button', { class: 'btn', text: tr('Soha ezen az oldalon', 'Never for this site'), onclick: () => act('never') }),
    ),
  );
}

new ResizeObserver(() => bg({ type: 'saveResize', token, height: Math.ceil(root.getBoundingClientRect().height) + 10 })).observe(root);
chrome.runtime.onMessage.addListener((m) => {
  if (m?.type === 'gs-state') render();
});
render();
