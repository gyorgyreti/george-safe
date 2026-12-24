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

/** Closes what is on top; the innermost screen comes first. False if there is nothing to close. */
export function stepBack(): boolean {
  for (let i = screens.length - 1; i >= 0; i--) if (screens[i]()) return true;
  return false;
}

/** From the first screen the app goes to the background as it is. */
export function handleBack() {
  if (!isMobile) return;
  const back = () => {
    if (!stepBack()) bubble.back().catch(() => {});
  };
  onBackButtonPress(back).catch(() => {});
  // From a screen that was opened again after the app had been swiped away (Back.kt in the gs-bubble plugin).
  window.addEventListener('phone-back', (e) => {
    e.preventDefault();
    back();
  });
}
