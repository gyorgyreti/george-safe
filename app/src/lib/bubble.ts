// Lebegő buborék Androidon (a gs-bubble bővítmény Kotlin oldala). Asztali gépen nem használjuk.
import { invoke, addPluginListener } from '@tauri-apps/api/core';
import { isMobile } from './api';
import { lang } from './i18n';

export interface BubbleStatus {
  permission: boolean;
  running: boolean;
  tapped: boolean;
}

const KEY = 'gs-bubble';

export const bubble = {
  /** A felhasználó bekapcsolta-e (ezen a telefonon). */
  get wanted() {
    return isMobile && localStorage.getItem(KEY) === '1';
  },
  set wanted(v: boolean) {
    localStorage.setItem(KEY, v ? '1' : '0');
  },
  /** Igaz, amíg a buborékról nyitott munkamenet tart: jelszómásolás után visszaküldjük az appot. */
  fromBubble: false,
  status: () => invoke<BubbleStatus>('plugin:gs-bubble|status', { lang }),
  permit: () => invoke<void>('plugin:gs-bubble|permit'),
  show: () => invoke<void>('plugin:gs-bubble|show', { lang }),
  hide: () => invoke<void>('plugin:gs-bubble|hide'),
  back: () => invoke<void>('plugin:gs-bubble|back'),
  onTap: (cb: () => void) => addPluginListener('gs-bubble', 'tap', cb),
  onHidden: (cb: () => void) => addPluginListener('gs-bubble', 'hidden', cb),
};

/** Indításkor: ha be van kapcsolva és van engedély, a buborék induljon el. */
export async function startBubbleIfWanted() {
  if (!bubble.wanted) return;
  try {
    const s = await bubble.status();
    if (s.permission && !s.running) await bubble.show();
  } catch {
    /* nincs buborék ezen az eszközön */
  }
}

/** Jelszómásolás után: ha a buborékról jött a felhasználó, vissza az előző alkalmazásba. */
export async function afterSecretCopy() {
  if (!isMobile || !bubble.fromBubble) return;
  bubble.fromBubble = false;
  setTimeout(() => bubble.back().catch(() => {}), 350);
}
