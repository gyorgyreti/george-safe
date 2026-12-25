import { invoke } from '@tauri-apps/api/core';
import { tr, isHu, locale } from './i18n';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/** Whether it runs on a phone (Android): no tab, panel, browser bridge or automatic start there. */
export const isMobile = /Android|iPhone|iPad/i.test(navigator.userAgent);

export interface SyncStatus {
  client_configured: boolean;
  signed_in: boolean;
  email: string;
  state: 'off' | 'idle' | 'syncing' | 'error' | 'conflict' | string;
  last_sync: number;
  error: string;
  remote_exists: boolean;
}

export interface Status {
  exists: boolean;
  unlocked: boolean;
  has_recovery: boolean;
  entries: number;
  sync: SyncStatus;
  platform: 'windows' | 'macos' | 'linux';
  version: string;
}

export interface Summary {
  id: string;
  title: string;
  username: string;
  url: string;
  color: string;
  favorite: boolean;
  on_tab: boolean;
  has_password: boolean;
  has_totp: boolean;
  tags: string[];
  modified: number;
  deleted: number;
  last_used: number;
  kind: Kind;
  key_names: string[];
}

/** Empty: password; "keys": keys */
export type Kind = '' | 'keys';

export interface CustomField {
  name: string;
  value: string;
  hidden: boolean;
}

export interface DetailField extends CustomField {
  /** For a file its original name, otherwise empty */
  file: string;
  size: number;
}

/** The name and size of the file stored in the field (vault-core's keys module describes the stored form). */
export function fileInfo(value: string): { name: string; size: number } | null {
  const m = /^data:application\/x-perecix-file;name=([^;]*);base64,/.exec(value);
  if (!m) return null;
  const len = value.length - m[0].length;
  return { name: decodeURIComponent(m[1]), size: (len / 4) * 3 - (value.endsWith('==') ? 2 : value.endsWith('=') ? 1 : 0) };
}

export function fmtSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toLocaleString(locale, { maximumFractionDigits: 1 })} KB`;
}

export interface Detail {
  kind: Kind;
  field_history: { field: DetailField; replaced: number }[];
  id: string;
  title: string;
  username: string;
  password_len: number;
  strength_bits: number;
  strength_label: string;
  urls: string[];
  has_totp: boolean;
  notes: string;
  tags: string[];
  favorite: boolean;
  on_tab: boolean;
  color: string;
  custom_fields: DetailField[];
  expires: string;
  created: number;
  modified: number;
  password_changed: number;
  deleted: number;
  history: number[];
}

export interface Entry {
  id: string;
  title: string;
  username: string;
  password: string;
  urls: string[];
  totp: string;
  notes: string;
  tags: string[];
  favorite: boolean;
  on_tab: boolean;
  color: string;
  custom_fields: CustomField[];
  expires: string;
  created: number;
  modified: number;
  password_changed: number;
  deleted: number;
  history: unknown[];
  last_used: number;
  /** How each item of urls matches, in the same order */
  url_modes: UrlMode[];
  autofill: boolean;
  autologin: boolean;
  kind: Kind;
}

export type UrlMode = 'domain' | 'url' | 'exact';

export interface UrlRule {
  url: string;
  mode: UrlMode;
}

export interface BrowserPairing {
  key_hash: string;
  name: string;
  created: number;
  last_seen: number;
}

export interface BrowserInfo {
  extension_dir: string;
  extension_id: string;
  pairings: BrowserPairing[];
}

export interface Counts {
  passwords: number;
  keys: number;
  favorites: number;
  tab: number;
  trash: number;
  tags: [string, number][];
  findings: number;
}

export interface GeneratorSettings {
  mode: 'chars' | 'words';
  length: number;
  lower: boolean;
  upper: boolean;
  digits: boolean;
  symbols: boolean;
  avoid_ambiguous: boolean;
  words: number;
  separator: string;
}

export interface SharedSettings {
  tab_order: string[];
  tab_sort: 'manual' | 'alpha' | 'recent';
  generator: GeneratorSettings;
  quick_unlock_days: number;
  autofill_exclusions: UrlRule[];
  never_save: UrlRule[];
  modified: number;
}

export interface LocalSettings {
  tab_edge: 'left' | 'right' | 'top' | 'bottom';
  tab_monitor: string;
  tab_ratio: number;
  tab_moved: number;
  tab_visible: boolean;
  open_mode: 'hover' | 'click';
  open_delay_ms: number;
  close_delay_ms: number;
  tab_color: string;
  tab_opacity: number;
  panel_width: number;
  font_size: number;
  show_username: boolean;
  user_copy_button: boolean;
  totp_button: boolean;
  url_button: boolean;
  autolock_minutes: number;
  clipboard_seconds: number;
  lock_on_screen_lock: boolean;
  hide_from_capture: boolean;
  autostart: boolean;
  theme: 'light' | 'dark' | 'system';
  language: 'system' | 'hu' | 'en';
  browser_enabled: boolean;
  browser_inline_popup: boolean;
  browser_launch_auto: boolean;
  google_email: string;
  sync_enabled: boolean;
  version: number;
}

export interface Finding {
  entry_id: string;
  title: string;
  kind: 'weak' | 'reused' | 'old' | 'expired' | 'expiring';
  detail: string;
}

export interface Breach {
  entry_id: string;
  title: string;
  count: number;
}

export interface TotpCode {
  code: string;
  remaining: number;
  period: number;
}

export interface LockedName {
  title: string;
  color: string;
}

export interface UpdateInfo {
  version: string;
  current: string;
  notes: string;
}

export interface ImportFile {
  name: string;
  kind: 'kdbx' | 'json' | 'csv';
}

export interface ImportPlan {
  source: string;
  total: number;
  duplicates: number;
  new: number;
  with_totp: number;
  sample: string[];
}

export interface QuickStatus {
  available: boolean;
  enabled: boolean;
  method: string;
  blocked: string | null;
}

export const api = {
  status: () => invoke<Status>('status'),
  createVault: (password: string) => invoke<void>('create_vault', { password }),
  unlock: (password: string) => invoke<void>('unlock', { password }),
  unlockQuick: () => invoke<void>('unlock_quick'),
  quickStatus: () => invoke<QuickStatus>('quick_status'),
  quickEnable: (password: string) => invoke<void>('quick_enable', { password }),
  quickDisable: () => invoke<void>('quick_disable'),
  unlockRecovery: (recovery: string, newPassword: string) => invoke<void>('unlock_recovery', { recovery, newPassword }),
  lock: () => invoke<void>('lock'),
  activity: () => invoke<void>('activity'),
  list: (view: string, query = '') => invoke<Summary[]>('list_entries', { view, query }),
  counts: () => invoke<Counts>('counts'),
  get: (id: string) => invoke<Detail>('get_entry', { id }),
  getForEdit: (id: string) => invoke<Entry>('get_entry_for_edit', { id }),
  reveal: (id: string, field: string) => invoke<string>('reveal', { id, field }),
  save: (entry: Entry) => invoke<string>('save_entry', { input: { entry } }),
  setFlag: (id: string, flag: 'favorite' | 'on_tab', value: boolean) => invoke<void>('set_flag', { id, flag, value }),
  action: (id: string, action: 'trash' | 'restore' | 'purge') => invoke<void>('entry_action', { id, action }),
  emptyTrash: () => invoke<number>('empty_trash'),
  setTabOrder: (ids: string[]) => invoke<void>('set_tab_order', { ids }),
  copy: (id: string, field: string) => invoke<number>('copy', { id, field }),
  copyText: (text: string) => invoke<number>('copy_text', { text }),
  totp: (id: string) => invoke<TotpCode>('totp_code', { id }),
  totpPreview: (secret: string) => invoke<TotpCode>('totp_preview', { secret }),
  openUrl: (id: string) => invoke<void>('open_url', { id }),
  generate: (settings: GeneratorSettings) => invoke<{ password: string; bits: number; label: string }>('generate', { settings }),
  strength: (password: string) => invoke<[number, string]>('strength', { password }),
  audit: () => invoke<Finding[]>('run_audit'),
  breaches: () => invoke<Breach[]>('check_breaches'),
  getSettings: () => invoke<LocalSettings>('get_settings'),
  setSettings: (settings: LocalSettings) => invoke<void>('set_settings', { settings }),
  getShared: () => invoke<SharedSettings>('get_shared'),
  setShared: (shared: SharedSettings) => invoke<void>('set_shared', { shared }),
  resetTab: () => invoke<void>('reset_tab'),
  locateTab: () => invoke<string>('locate_tab'),
  changePassword: (old: string, nw: string) => invoke<boolean>('change_password', { old, new: nw }),
  createRecovery: () => invoke<string>('create_recovery_key'),
  removeRecovery: () => invoke<void>('remove_recovery_key'),
  exportTo: (kind: 'backup' | 'csv') => invoke<boolean>('export', { kind }),
  keyFilePick: () => invoke<string | null>('key_file_pick'),
  keyFileSave: (id: string, field: string) => invoke<boolean>('key_file_save', { id, field }),
  importPick: () => invoke<ImportFile | null>('import_pick'),
  importPreview: (password?: string) => invoke<ImportPlan>('import_preview', { password: password ?? null }),
  importCommit: () => invoke<number>('import_commit'),
  importCancel: () => invoke<void>('import_cancel'),
  openEditor: (route?: string) => invoke<void>('open_editor', { route }),
  panelPin: (pinned: boolean) => invoke<void>('panel_pin', { pinned }),
  panelToggleFromTab: () => invoke<void>('panel_toggle_from_tab'),
  panelClose: () => invoke<void>('panel_close'),
  panelResize: (height: number) => invoke<void>('panel_resize', { height }),
  panelState: () => invoke<[boolean, boolean]>('panel_state'),
  lockedNames: () => invoke<LockedName[]>('locked_names'),
  quit: () => invoke<void>('quit'),
  syncLogin: () => invoke<string>('sync_login'),
  syncLogout: () => invoke<void>('sync_logout'),
  syncNow: () => invoke<void>('sync_now'),
  syncStatus: () => invoke<SyncStatus>('sync_status'),
  syncResolve: (keep: 'remote' | 'local') => invoke<void>('sync_resolve', { keep }),
  installGoogleClient: () => invoke<boolean>('install_google_client'),
  updateCheck: () => invoke<UpdateInfo | null>('update_check'),
  updatePending: () => invoke<UpdateInfo | null>('update_pending'),
  updateInstall: () => invoke<void>('update_install'),
  browserInfo: () => invoke<BrowserInfo>('browser_info'),
  browserUnpair: (keyHash: string) => invoke<void>('browser_unpair', { keyHash }),
  syncAdoptPassword: (password: string) => invoke<void>('sync_adopt_password', { password }),
};

export function on(event: string, cb: (payload: any) => void): Promise<UnlistenFn> {
  return listen(event, (e) => cb(e.payload));
}

export function errText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e && typeof e === 'object' && 'message' in e) return String((e as any).message);
  return String(e);
}

/** Cancelling the quick unlock or choosing the master password is not an error (biometric.rs). */
export function isCancelled(message: string): boolean {
  return ['Megszakítva.', 'Cancelled.', 'Mesterjelszó választva.', 'Master password chosen.'].includes(message);
}

let lastActivity = 0;
export function noteActivity() {
  const now = Date.now();
  if (now - lastActivity > 5000) {
    lastActivity = now;
    api.activity().catch(() => {});
  }
}

const PALETTE = ['#0F766E', '#1D4ED8', '#B45309', '#334155', '#B91C1C', '#4338CA', '#047857', '#6D28D9', '#BE185D', '#0369A1'];
export function colorFor(title: string, color?: string): string {
  if (color && /^#[0-9a-fA-F]{6}$/.test(color)) return color;
  let h = 0;
  for (const ch of title) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return PALETTE[h % PALETTE.length];
}

export function initial(title: string): string {
  const t = title.trim();
  return t ? [...t][0].toUpperCase() : '?';
}

export function fmtDate(ms: number): string {
  if (!ms) return '';
  const d = new Date(ms);
  if (!isHu) return d.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
  return `${d.getFullYear()}. ${String(d.getMonth() + 1).padStart(2, '0')}. ${String(d.getDate()).padStart(2, '0')}.`;
}

export function fmtAgo(ms: number): string {
  if (!ms) return tr('még nem', 'not yet');
  const s = Math.round((Date.now() - ms) / 1000);
  if (s < 10) return tr('épp most', 'just now');
  if (s < 60) return tr(`${s} mp-e`, `${s} s ago`);
  const m = Math.round(s / 60);
  if (m < 60) return tr(`${m} perce`, `${m} min ago`);
  const h = Math.round(m / 60);
  if (h < 24) return tr(`${h} órája`, `${h} h ago`);
  return fmtDate(ms);
}

export function applyTheme(theme: string) {
  const dark = theme === 'dark' || (theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}
