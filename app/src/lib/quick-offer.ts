// Whether quick unlock may be offered on this device after the master password was typed. "Not now" is remembered
// here; the switch in the settings stays.
import { api } from './api';

const KEY = 'gs-quick-offer';

export const declineQuickOffer = () => localStorage.setItem(KEY, 'no');

/** The name of the method to offer, or an empty string. */
export async function quickToOffer(): Promise<string> {
  if (localStorage.getItem(KEY) === 'no') return '';
  const q = await api.quickStatus().catch(() => null);
  return q?.available && !q.enabled ? q.method : '';
}
