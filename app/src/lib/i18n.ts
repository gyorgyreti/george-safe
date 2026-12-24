// The interface's language. Every text is in the code in Hungarian and English side by side: tr('Hungarian', 'English').
// The app decides the language (the setting, or the system's language). main.ts asks for it when the
// window loads, before the interface is shown; when the language changes, the window reloads.
import { invoke } from '@tauri-apps/api/core';

export type Lang = 'hu' | 'en';

export let lang: Lang = 'en';
export let isHu = false;
/** For formatting numbers and dates. */
export let locale = 'en-GB';

export async function initLang() {
  const browser = navigator.language || '';
  lang = await invoke<Lang>('language', { browser }).catch(() => (browser.startsWith('hu') ? 'hu' : 'en'));
  isHu = lang === 'hu';
  locale = isHu ? 'hu-HU' : 'en-GB';
  document.documentElement.lang = lang;
}

/** Call it only when rendering (from a component or a function): the language is not known yet while modules load. */
export function tr(hu: string, en: string): string {
  return isHu ? hu : en;
}
