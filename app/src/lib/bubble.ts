// Floating bubble on Android (the Kotlin side of the gs-bubble plugin). Not used on desktops.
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
  /** Whether the user has turned it on (on this phone). */
  get wanted() {
    return isMobile && localStorage.getItem(KEY) === '1';
  },
  set wanted(v: boolean) {
    localStorage.setItem(KEY, v ? '1' : '0');
  },
  /** True while a session opened from the bubble lasts: after copying a password we send the app back. */
  fromBubble: false,
  status: () => invoke<BubbleStatus>('plugin:gs-bubble|status', { lang }),
  permit: () => invoke<void>('plugin:gs-bubble|permit'),
  show: () => invoke<void>('plugin:gs-bubble|show', { lang }),
  hide: () => invoke<void>('plugin:gs-bubble|hide'),
  back: () => invoke<void>('plugin:gs-bubble|back'),
  onTap: (cb: () => void) => addPluginListener('gs-bubble', 'tap', cb),
  onHidden: (cb: () => void) => addPluginListener('gs-bubble', 'hidden', cb),
};

/** At start: if it is turned on and allowed, the bubble should start. */
export async function startBubbleIfWanted() {
  if (!bubble.wanted) return;
  try {
    const s = await bubble.status();
    if (s.permission && !s.running) await bubble.show();
  } catch {
    /* this device has no bubble */
  }
}

/** After copying a password: if the user came from the bubble, back to the previous app. */
export async function afterSecretCopy() {
  if (!isMobile || !bubble.fromBubble) return;
  bubble.fromBubble = false;
  setTimeout(() => bubble.back().catch(() => {}), 350);
}
