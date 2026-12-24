// The phone's own Back button and gesture. It is handled here and not through the browser's history: the webview skips
// history entries that were added without a touch, and then Back leaves the app from the middle of it.
import { onDestroy } from 'svelte';
import { onBackButtonPress } from '@tauri-apps/api/app';
import { isMobile } from './api';
import { bubble } from './bubble';

const screens: (() => boolean)[] = [];

/** Call it while the component is being set up. `close` closes what is on top in it, and tells whether there was anything. */
export function onBack(close: () => boolean) {
  screens.push(close);
  onDestroy(() => {
    screens.splice(screens.indexOf(close), 1);
  });
}

/** The innermost screen comes first; if there is nothing to close, the app goes to the background as it is. */
export function handleBack() {
  if (!isMobile) return;
  onBackButtonPress(() => {
    for (let i = screens.length - 1; i >= 0; i--) if (screens[i]()) return;
    bubble.back().catch(() => {});
  }).catch(() => {});
}
