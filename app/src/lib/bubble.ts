// Floating padlock on Android (the Kotlin side of the gs-bubble plugin). Not used on desktops.
import { invoke, addPluginListener } from '@tauri-apps/api/core';
import { isMobile } from './api';
import { lang } from './i18n';

export interface BubbleStatus {
  permission: boolean;
  running: boolean;
  /** What the user chose; missing until they have answered. It is on by default. */
  on?: boolean;
}

/** Before 0.9.5 the choice was kept here. */
const OLD_KEY = 'gs-bubble';

export const bubble = {
  status: () => invoke<BubbleStatus>('plugin:gs-bubble|status', { lang }),
  permit: () => invoke<void>('plugin:gs-bubble|permit'),
  /** Turns it on; fails if it is not allowed yet, but the choice is kept. */
  show: () => invoke<void>('plugin:gs-bubble|show', { lang }),
  hide: () => invoke<void>('plugin:gs-bubble|hide'),
  back: () => invoke<void>('plugin:gs-bubble|back'),
  onHidden: (cb: () => void) => addPluginListener('gs-bubble', 'hidden', cb),
};

/** Starts the padlock unless the user has turned it off. True if the user has to be asked for the permission first. */
export async function startBubble(): Promise<boolean> {
  if (!isMobile) return false;
  try {
    const s = await bubble.status();
    if (s.on === undefined && localStorage.getItem(OLD_KEY) === '0') {
      await bubble.hide();
      return false;
    }
    if (s.on === false) return false;
    if (s.permission && !s.running) await bubble.show();
    return !s.permission && s.on === undefined;
  } catch {
    return false; // this device has no padlock
  }
}
