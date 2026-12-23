import { mount } from 'svelte';
import { listen } from '@tauri-apps/api/event';
import './lib/base.css';
import { initLang } from './lib/i18n';
import Tab from './views/Tab.svelte';
import Panel from './views/Panel.svelte';
import Editor from './views/Editor.svelte';
import Hint from './views/Hint.svelte';

const hash = location.hash.replace(/^#/, '');
const view = hash.split('/')[0] || 'editor';
const target = document.getElementById('app')!;
document.body.dataset.view = view;

const Component = view === 'tab' ? Tab : view === 'panel' ? Panel : view === 'hint' ? Hint : Editor;
initLang().then(() => mount(Component, { target, props: { route: hash.split('/').slice(1).join('/') } }));

// Nyelvváltás: az ablak az új nyelven töltődik újra; a szerkesztő a nyelvválasztó oldalán marad.
listen('language-changed', () => {
  if (view === 'editor') history.replaceState(null, '', '#editor/settings/general');
  location.reload();
});

// A jobb klikkes böngészőmenü és a szövegkijelölés letiltása ott, ahol nincs rá szükség.
window.addEventListener('contextmenu', (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest('input, textarea, .selectable')) e.preventDefault();
});
