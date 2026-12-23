// A felület nyelve. Minden szöveg magyarul és angolul egymás mellett áll a kódban: tr('magyar', 'English').
// A nyelvet a program dönti el (beállítás, illetve a rendszer nyelve). A main.ts az ablak
// betöltésekor, a felület megjelenítése előtt kéri le; nyelvváltáskor az ablak újratölt.
import { invoke } from '@tauri-apps/api/core';

export type Lang = 'hu' | 'en';

export let lang: Lang = 'en';
export let isHu = false;
/** Számok és dátumok formázásához. */
export let locale = 'en-GB';

export async function initLang() {
  const browser = navigator.language || '';
  lang = await invoke<Lang>('language', { browser }).catch(() => (browser.startsWith('hu') ? 'hu' : 'en'));
  isHu = lang === 'hu';
  locale = isHu ? 'hu-HU' : 'en-GB';
  document.documentElement.lang = lang;
}

/** Csak megjelenítéskor hívható (komponensből, függvényből), modulbetöltéskor még nincs meg a nyelv. */
export function tr(hu: string, en: string): string {
  return isHu ? hu : en;
}
