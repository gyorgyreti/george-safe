// Perecix Safe Chrome extension: content script.
// It recognises the sign-in fields, fills them in, shows the popup next to the field and the
// save bar, and offers to save the new password when the form is submitted.
(() => {
  if (window.__perecixSafe) return;
  window.__perecixSafe = true;

  const TOP = window === window.top;
  const USER_RE = /user|login|email|e-mail|mail|account|azonos|felhaszn|fiók|ugyfel|ügyfél|identifier|signin/i;
  const NEW_RE = /new|uj|új|confirm|megerős|megeros|repeat|ismét|ismet|again|retype|register|signup|regisztr/i;
  const OTP_RE = /otp|totp|2fa|mfa|one.?time|verif|ellenőrz|ellenorz|\bkód\b|\bkod\b|\bcode\b|token|authenticator/i;
  const SUBMIT_RE = /log ?in|sign ?in|belép|belep|bejelentkez|tovább|tovabb|next|continue|submit|küld|kuld|ok\b|verify|ellenőr|mehet|elfogad/i;

  const bg = (msg) => chrome.runtime.sendMessage(msg).catch(() => ({}));

  // ---------------------------------------------------------------------------
  // Fields
  // ---------------------------------------------------------------------------

  function visible(el) {
    if (el.disabled || el.readOnly) return false;
    return shown(el);
  }

  /** Whether it is visible (a disabled button is visible too, it just can't be pressed yet). */
  function shown(el) {
    if (!el.isConnected) return false;
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    const cs = getComputedStyle(el);
    return cs.visibility !== 'hidden' && cs.display !== 'none' && cs.opacity !== '0';
  }

  function attrs(el) {
    return [el.name, el.id, el.placeholder, el.getAttribute('aria-label'), el.autocomplete, el.className, labelText(el)].filter(Boolean).join(' ');
  }

  function labelText(el) {
    if (el.labels && el.labels.length) return Array.from(el.labels, (l) => l.textContent).join(' ');
    return '';
  }

  const TEXTY = new Set(['text', 'email', 'tel', 'url', '', 'search', 'number']);

  function isNewPassword(el, allPw) {
    const ac = (el.autocomplete || '').toLowerCase();
    if (ac.includes('new-password')) return true;
    if (ac.includes('current-password')) return false;
    const scope = el.form || document;
    const sameScope = allPw.filter((p) => (p.form || document) === scope);
    if (sameScope.length >= 2) return true;
    return NEW_RE.test(attrs(el));
  }

  function isOtp(el) {
    const ac = (el.autocomplete || '').toLowerCase();
    if (ac.includes('one-time-code')) return true;
    if (!TEXTY.has(el.type) && el.type !== 'password') return false;
    const ml = el.maxLength > 0 ? el.maxLength : 99;
    const short = ml <= 8 || el.inputMode === 'numeric' || el.pattern === '[0-9]*' || el.type === 'number';
    return short && OTP_RE.test(attrs(el)) && !USER_RE.test(el.name || '');
  }

  /** The page's fields that can be filled in. */
  function scanFields() {
    const inputs = Array.from(document.querySelectorAll('input')).filter((i) => i.type !== 'hidden' && visible(i));
    const pw = inputs.filter((i) => i.type === 'password');
    const otp = inputs.filter((i) => isOtp(i));
    const pwReal = pw.filter((i) => !otp.includes(i));
    const newPw = pwReal.filter((i) => isNewPassword(i, pwReal));
    const curPw = pwReal.filter((i) => !newPw.includes(i));
    const firstPw = curPw[0] || newPw[0];
    let user = null;
    if (firstPw) {
      // The nearest text field before the password field in the same form.
      const scope = firstPw.form;
      const before = inputs.filter((i) => TEXTY.has(i.type) && !otp.includes(i) && (!scope || i.form === scope) && (i.compareDocumentPosition(firstPw) & Node.DOCUMENT_POSITION_FOLLOWING));
      user = before.reverse().find((i) => USER_RE.test(attrs(i)) || (i.autocomplete || '').includes('username')) || before[0] || null;
    } else {
      // First step of a sign-in with several steps: only a user name.
      user = inputs.find((i) => TEXTY.has(i.type) && !otp.includes(i) && ((i.autocomplete || '').match(/username|email/) || i.type === 'email' || USER_RE.test(attrs(i))) && !/search|keres/i.test(attrs(i))) || null;
      if (user && !user.form && !document.querySelector('button, input[type=submit]')) user = null;
    }
    return { user, curPw, newPw, otp };
  }

  function kindOf(el, f) {
    if (f.otp.includes(el)) return 'otp';
    if (f.newPw.includes(el)) return 'new';
    if (f.curPw.includes(el)) return 'password';
    if (el === f.user) return 'username';
    return null;
  }

  function setValue(el, v) {
    if (v == null) return;
    el.focus({ preventScroll: true });
    const desc = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
    desc.set.call(el, v);
    el.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertReplacementText', data: v }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    filled.add(el);
  }

  function fillOtp(f, code) {
    if (!code || !f.otp.length) return false;
    // A separate field for each digit (e.g. 6 fields of one character)
    const singles = f.otp.filter((i) => i.maxLength === 1);
    if (singles.length >= code.length) {
      singles.slice(0, code.length).forEach((i, n) => setValue(i, code[n]));
    } else {
      setValue(f.otp[0], code);
    }
    return true;
  }

  const filled = new WeakSet();

  function fill(creds, only) {
    const f = scanFields();
    if (only === 'otp') return fillOtp(f, creds.totp) && f.otp[0];
    let last = null;
    if (f.user && creds.username) {
      setValue(f.user, creds.username);
      last = f.user;
      sessionStorage.setItem('__gs_user', creds.username);
    }
    for (const p of f.curPw) {
      setValue(p, creds.password);
      last = p;
    }
    if (!f.curPw.length && !f.user && f.otp.length && fillOtp(f, creds.totp)) last = f.otp[0];
    else if (!f.curPw.length && !f.user && f.newPw.length === 0 && f.otp.length === 0) return null;
    if (last) last.blur();
    return last;
  }

  /** Pages often enable the button only a little after the fill (validation). */
  function submitFrom(field, tries = 0) {
    if (!field.isConnected) return;
    const form = field.form;
    const scope = form || field.closest('div, section, main') || document;
    const btns = Array.from(scope.querySelectorAll('button, input[type=submit], input[type=button], [role=button]')).filter(shown);
    const btn =
      btns.find((b) => b.type === 'submit' && b.tagName !== 'DIV') ||
      btns.find((b) => SUBMIT_RE.test(b.textContent || b.value || b.getAttribute('aria-label') || '')) ||
      (form && btns.find((b) => b.tagName === 'BUTTON' && !b.getAttribute('type')));
    if (btn) {
      const off = btn.disabled || btn.getAttribute('aria-disabled') === 'true';
      if (off && tries < 15) {
        setTimeout(() => submitFrom(field, tries + 1), 200);
        return;
      }
      btn.click();
      return;
    }
    if (form) {
      if (form.requestSubmit) form.requestSubmit();
      else form.submit();
      return;
    }
    for (const t of ['keydown', 'keypress', 'keyup']) field.dispatchEvent(new KeyboardEvent(t, { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true }));
  }

  // ---------------------------------------------------------------------------
  // Automatic fill
  // ---------------------------------------------------------------------------

  let last = { state: 'not_running', entries: [], inline_popup: true };
  const autoDoneFor = new Set();
  let scanning = false;

  async function scan() {
    if (scanning) return;
    const f = scanFields();
    if (!f.user && !f.curPw.length && !f.newPw.length && !f.otp.length) return;
    scanning = true;
    try {
      last = await bg({ type: 'scan', prefer: sessionStorage.getItem('__gs_entry') || '' });
      if (!last || last.error) return;
      // In a sign-in with several steps (first the name, then the password at the same address, then the code)
      // each step counts separately, otherwise the password step would be left out.
      const stage = f.curPw.length ? 'pw' : f.user ? 'user' : f.otp.length ? 'otp' : 'new';
      if (last.excluded || autoDoneFor.has(location.href + '#' + stage)) return;
      if (!last.auto) {
        // Several accounts match the page: a chooser at the field (it goes on with the first after 10 s).
        const target = f.user || f.curPw[0] || f.otp[0];
        if (last.choose && target && TOP) {
          autoDoneFor.add(location.href + '#' + stage);
          target.focus({ preventScroll: true });
          openPop(target, kindOf(target, f), { chooser: true, stage });
        }
        return;
      }
      // Do not overwrite what the user has already typed.
      if (f.curPw.some((p) => p.value) && !f.curPw.every((p) => filled.has(p))) return;
      if (!f.curPw.length && f.user && f.user.value && !filled.has(f.user) && !f.otp.length) return;
      autoDoneFor.add(location.href + '#' + stage);
      sessionStorage.setItem('__gs_entry', last.auto.id);
      const r = await bg({ type: 'autofill', entry: last.auto.id, autologin: last.auto.autologin, stage });
      if (!r || !r.creds) return;
      const lastField = fill(r.creds);
      if (lastField && r.submit) setTimeout(() => submitFrom(lastField), 600);
      if (r.failed) toast(await isHu() ? 'Az automatikus belépés nem sikerült, ezért most nem próbálkozom újra.' : 'Automatic sign-in failed, so it won\'t be tried again for now.');
    } finally {
      scanning = false;
    }
  }

  let timer;
  const observer = new MutationObserver(() => {
    clearTimeout(timer);
    timer = setTimeout(scan, 400);
  });
  observer.observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['type', 'style', 'class', 'hidden'] });
  addEventListener('pageshow', () => setTimeout(scan, 100));
  setTimeout(scan, 50);

  // ---------------------------------------------------------------------------
  // Popup at the field
  // ---------------------------------------------------------------------------

  let pop = null; // { host, frame, field }

  function closePop(focusField) {
    if (!pop) return;
    const f = pop.field;
    pop.host.remove();
    pop = null;
    if (focusField && f) {
      // A closed popup must not open again because the focus returns to the field.
      // Clicking into the field brings it up again.
      dismissed.add(f);
      f.focus({ preventScroll: true });
    }
  }

  const dismissed = new WeakSet();
  document.addEventListener(
    'pointerdown',
    (ev) => {
      const el = ev.target;
      if (!(el instanceof HTMLInputElement) || !dismissed.has(el)) return;
      dismissed.delete(el);
      if (document.activeElement === el) {
        const kind = kindOf(el, scanFields());
        if (kind && shouldPop(kind)) openPop(el, kind);
      }
    },
    true,
  );

  function placePop() {
    if (!pop) return;
    const r = pop.field.getBoundingClientRect();
    const w = 320;
    let left = r.left + scrollX;
    left = Math.max(scrollX + 4, Math.min(left, scrollX + innerWidth - w - 8));
    // Placed above the field if it fits there: Chrome's own list of passwords and passkeys opens below it
    // and would cover it. If there is no room above, it stays below.
    const h = pop.height || 120;
    const top = r.top > h + 8 ? r.top - h - 4 : r.bottom + 4;
    Object.assign(pop.host.style, { left: `${left}px`, top: `${top + scrollY}px` });
  }

  async function openPop(field, kind, opts = {}) {
    if (pop && pop.field === field && !opts.chooser) return;
    closePop();
    const { token } = await bg({ type: 'inlineOpen', field: kind, chooser: !!opts.chooser, stage: opts.stage || '' });
    if (!token || document.activeElement !== field) return;
    const host = document.createElement('perecix-safe-popup');
    Object.assign(host.style, { position: 'absolute', zIndex: '2147483647', width: '320px', height: '0px', margin: '0', padding: '0', border: '0', display: 'block' });
    const root = host.attachShadow({ mode: 'closed' });
    const frame = document.createElement('iframe');
    frame.src = chrome.runtime.getURL(`inline.html#${token}`);
    frame.setAttribute('allowtransparency', 'true');
    Object.assign(frame.style, { width: '320px', height: '100%', border: '0', colorScheme: 'normal', background: 'transparent', display: 'block' });
    root.appendChild(frame);
    (document.body || document.documentElement).appendChild(host);
    pop = { host, frame, field, height: 0 };
    placePop();
  }

  function shouldPop(kind) {
    if (!last || last.inline_popup === false || last.excluded) return false;
    const st = last.state;
    if (st === 'unlocked') {
      if (kind === 'new') return true;
      if (kind === 'otp') return last.entries.some((e) => e.has_totp);
      return last.entries.length > 0;
    }
    // Locked, not running, pairing needed: we tell it at the password field (and at the code field).
    if (st === 'not_installed' || st === 'disabled') return false;
    return kind === 'password' || kind === 'new';
  }

  document.addEventListener(
    'focusin',
    (ev) => {
      const el = ev.target;
      if (!(el instanceof HTMLInputElement)) return;
      const kind = kindOf(el, scanFields());
      if (!kind) return closePop();
      if (dismissed.has(el)) return;
      if (shouldPop(kind)) openPop(el, kind);
      else if (pop && pop.field !== el) closePop();
    },
    true,
  );

  document.addEventListener(
    'focusout',
    () => {
      setTimeout(() => {
        if (!pop) return;
        const a = document.activeElement;
        if (a === pop.field || a === pop.host) return;
        closePop();
      }, 150);
    },
    true,
  );

  document.addEventListener(
    'keydown',
    (ev) => {
      if (!pop) return;
      if (ev.key === 'Escape') {
        closePop();
      } else if (ev.key === 'ArrowDown' && ev.target === pop.field) {
        ev.preventDefault();
        pop.frame.focus();
        pop.frame.contentWindow?.postMessage('gs-focus', '*');
      }
    },
    true,
  );

  document.addEventListener(
    'mousedown',
    (ev) => {
      if (pop && ev.target !== pop.host && ev.target !== pop.field) closePop();
    },
    true,
  );

  addEventListener('scroll', placePop, true);
  addEventListener('resize', placePop);

  // ---------------------------------------------------------------------------
  // Offering to save
  // ---------------------------------------------------------------------------

  function captureFrom(scopeEl) {
    const f = scanFields();
    const inScope = (i) => !scopeEl || !scopeEl.contains || scopeEl.contains(i) || i.form === scopeEl;
    const newPw = f.newPw.filter(inScope).find((p) => p.value);
    const cur = f.curPw.filter(inScope).find((p) => p.value);
    const password = (newPw || cur)?.value;
    if (!password) {
      const u = f.user && f.user.value;
      if (u) sessionStorage.setItem('__gs_user', u);
      return;
    }
    const username = (f.user && f.user.value) || sessionStorage.getItem('__gs_user') || '';
    bg({ type: 'capture', username, password });
    // Single-page applications have no new page load: we ask a little later.
    setTimeout(askSave, 2500);
  }

  document.addEventListener('submit', (ev) => captureFrom(ev.target), true);
  document.addEventListener(
    'click',
    (ev) => {
      const b = ev.target instanceof Element && ev.target.closest('button, input[type=submit], [role=button]');
      if (b && (b.type === 'submit' || SUBMIT_RE.test(b.textContent || b.value || ''))) captureFrom(b.form || b.closest('form') || null);
    },
    true,
  );
  document.addEventListener(
    'keydown',
    (ev) => {
      if (ev.key === 'Enter' && ev.target instanceof HTMLInputElement && ev.target.type === 'password') captureFrom(ev.target.form || null);
    },
    true,
  );

  let bar = null;
  async function askSave() {
    if (!TOP || bar) return;
    const { token } = await bg({ type: 'pendingSave' });
    if (!token || bar) return;
    const host = document.createElement('perecix-safe-savebar');
    Object.assign(host.style, { position: 'fixed', top: '12px', right: '12px', zIndex: '2147483647', width: '360px', height: '150px', display: 'block' });
    const root = host.attachShadow({ mode: 'closed' });
    const frame = document.createElement('iframe');
    frame.src = chrome.runtime.getURL(`savebar.html#${token}`);
    Object.assign(frame.style, { width: '100%', height: '100%', border: '0', colorScheme: 'normal', background: 'transparent' });
    root.appendChild(frame);
    (document.body || document.documentElement).appendChild(host);
    bar = host;
  }
  if (TOP) setTimeout(askSave, 600);

  // ---------------------------------------------------------------------------
  // Short message on the page (e.g. a failed automatic sign-in)
  // ---------------------------------------------------------------------------

  /** The app's language (stored by the background script), the browser's before connecting. */
  async function isHu() {
    const { lang } = await chrome.storage.local.get('lang');
    return (lang || chrome.i18n.getUILanguage()).startsWith('hu');
  }

  function toast(text) {
    const host = document.createElement('perecix-safe-toast');
    Object.assign(host.style, { position: 'fixed', bottom: '16px', right: '16px', zIndex: '2147483647', display: 'block' });
    const root = host.attachShadow({ mode: 'closed' });
    const d = document.createElement('div');
    d.textContent = `Perecix Safe: ${text}`;
    Object.assign(d.style, { font: '13px system-ui, sans-serif', background: '#141414', color: '#fff', padding: '10px 14px', borderRadius: '8px', boxShadow: '0 6px 24px rgba(0,0,0,.25)', maxWidth: '360px' });
    root.appendChild(d);
    (document.body || document.documentElement).appendChild(host);
    setTimeout(() => host.remove(), 6000);
  }

  // ---------------------------------------------------------------------------
  // Messages from the background script
  // ---------------------------------------------------------------------------

  chrome.runtime.onMessage.addListener((m) => {
    switch (m?.type) {
      case 'gs-fill': {
        closePop();
        if (m.entry) sessionStorage.setItem('__gs_entry', m.entry);
        const lf = fill(m.creds, m.only);
        if (lf && m.submit) setTimeout(() => submitFrom(lf), 600);
        break;
      }
      case 'gs-generated': {
        const f = scanFields();
        const targets = f.newPw.length ? f.newPw : pop ? [pop.field] : [];
        closePop();
        for (const p of targets) setValue(p, m.password);
        bg({ type: 'generated', password: m.password, username: (f.user && f.user.value) || '' });
        break;
      }
      case 'gs-inline-size':
        if (pop) {
          pop.height = m.height;
          pop.host.style.height = `${m.height}px`;
          placePop();
        }
        break;
      case 'gs-inline-close':
        closePop(m.focus);
        break;
      case 'gs-savebar-size':
        if (bar) bar.style.height = `${m.height}px`;
        break;
      case 'gs-savebar-close':
        bar?.remove();
        bar = null;
        break;
      case 'gs-state':
      case 'gs-changed':
        if (m.type === 'gs-state' && m.state === 'unlocked') autoDoneFor.clear();
        setTimeout(scan, 100);
        break;
    }
  });
})();
