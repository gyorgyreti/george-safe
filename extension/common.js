// Közös segédfüggvények a bővítmény saját oldalaihoz.
export const bg = (msg) => chrome.runtime.sendMessage(msg).then((r) => r || {}, (e) => ({ error: String(e?.message || e) }));

const COLORS = ['#0F766E', '#1D4ED8', '#B45309', '#334155', '#B91C1C', '#4338CA', '#047857', '#6D28D9', '#BE185D'];
export function colorFor(e) {
  if (e.color) return e.color;
  let h = 0;
  for (const c of e.title || '?') h = (h * 31 + c.codePointAt(0)) >>> 0;
  return COLORS[h % COLORS.length];
}

/** Elem létrehozása; a szöveg mindig textContent-ként kerül bele. */
export function el(tag, props = {}, ...children) {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === 'class') n.className = v;
    else if (k === 'text') n.textContent = v;
    else if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) n.setAttribute(k, v === true ? '' : v);
  }
  for (const c of children.flat()) if (c != null && c !== false) n.append(c);
  return n;
}

/** A lakat és a felirat egy logóként. */
export function brand() {
  return el('span', { class: 'brand' }, el('img', { src: 'logo.svg', alt: '' }), el('span', {}, 'Perecix ', el('span', { class: 'app', text: 'Safe' })));
}

export function entryRow(e, onClick, extra) {
  return el(
    'button',
    { class: 'item', onclick: onClick, title: e.username ? `${e.title} – ${e.username}` : e.title },
    el('span', { class: 'dot', style: `background:${colorFor(e)}`, text: (e.title || '?').trim().charAt(0).toUpperCase() }),
    el('span', { class: 'txt' }, el('div', { class: 'title', text: e.title }), e.username ? el('div', { class: 'user', text: e.username }) : null),
    extra || null,
  );
}

/** Üzenet és gomb az app állapotától függően. Igazat ad, ha a széf fel van oldva. */
export function stateBlock(state, refresh, root) {
  const msgs = {
    not_installed: 'Kapcsold be a Perecix Safe beállításaiban a Böngésző oldalon a Chrome-bővítményt.',
    disabled: 'A Chrome-bővítmény ki van kapcsolva a Perecix Safe beállításaiban (Böngésző).',
    not_running: 'A Perecix Safe nem fut ezen a gépen.',
    not_paired: 'A bővítményt párosítani kell a Perecix Safe-fel.',
    locked: 'A széf zárolva van.',
    no_vault: 'Még nincs széf: hozd létre a Perecix Safe-ben.',
  };
  const btns = {
    not_running: ['Perecix Safe indítása', 'launch'],
    not_paired: ['Párosítás', 'pair'],
    locked: ['Feloldás', 'unlock'],
    no_vault: ['Perecix Safe megnyitása', 'unlock'],
  };
  const err = el('div', { class: 'error' });
  root.append(el('div', { class: 'msg', text: msgs[state] || 'Kapcsolódás…' }));
  const b = btns[state];
  if (b) {
    const btn = el('button', {
      class: 'btn primary',
      text: b[0],
      onclick: async () => {
        btn.disabled = true;
        btn.textContent = state === 'not_paired' ? 'Engedélyezd az appban…' : state === 'not_running' ? 'Indítás…' : 'Megnyitva az appban…';
        const r = await bg({ type: b[1] });
        if (r.error) {
          err.textContent = r.error === 'not_running' ? 'Az app nem érhető el.' : r.error;
          btn.disabled = false;
          btn.textContent = b[0];
        } else refresh();
      },
    });
    root.append(el('div', { class: 'actions' }, btn), err);
  }
}
