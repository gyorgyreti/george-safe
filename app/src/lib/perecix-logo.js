/* <perecix-logo>: the Perecix logo as a custom element. No dependencies, works in any front end.
   Made by source/build.py from source/element.js: change that, not web/perecix-logo.js. */
const G = {"rope":[[52.0,148.0,0],[54.12,145.88,3.0],[56.24,143.76,6.0],[58.36,141.64,9.0],[60.49,139.51,12.0],[62.61,137.39,15.0],[64.73,135.27,18.0],[66.85,133.15,21.0],[68.97,131.03,24.0],[71.09,128.91,27.0],[73.21,126.79,30.0],[75.34,124.66,33.0],[77.46,122.54,36.0],[79.58,120.42,39.0],[81.7,118.3,42.0],[83.82,116.18,45.0],[85.94,114.06,48.0],[88.06,111.94,51.0],[90.19,109.81,54.0],[92.31,107.69,57.0],[94.43,105.57,60.0],[96.55,103.45,63.0],[98.67,101.33,66.0],[100.79,99.21,69.0],[102.91,97.09,72.0],[105.04,94.96,75.0],[107.16,92.84,78.0],[109.28,90.72,81.0],[111.4,88.6,84.0],[113.52,86.48,87.0],[115.64,84.36,90.0],[117.76,82.24,93.0],[119.89,80.11,96.0],[122.01,77.99,99.01],[124.13,75.87,102.01],[126.25,73.75,105.01],[128.37,71.63,108.01],[130.49,69.51,111.01],[132.61,67.39,114.01],[134.74,65.26,117.01],[136.86,63.14,120.01],[138.98,61.02,123.01],[141.1,58.9,126.01],[143.22,56.78,129.01],[145.34,54.66,132.01],[147.47,52.54,135.01],[149.61,50.44,138.01],[151.81,48.41,141.0],[154.14,46.54,143.99],[156.65,44.93,146.97],[159.32,43.61,149.95],[162.13,42.61,152.93],[165.03,41.94,155.92],[167.99,41.61,158.9],[170.97,41.62,161.88],[173.93,41.98,164.86],[176.83,42.67,167.84],[179.63,43.69,170.82],[182.29,45.03,173.8],[184.78,46.67,176.78],[187.07,48.58,179.77],[189.12,50.74,182.75],[190.9,53.13,185.73],[192.4,55.7,188.71],[193.59,58.43,191.69],[194.47,61.28,194.67],[195.0,64.21,197.65],[195.2,67.19,200.63],[195.05,70.16,203.62],[194.59,73.11,206.6],[193.89,76.02,209.6],[193.03,78.9,212.6],[192.07,81.74,215.59],[191.01,84.54,218.59],[189.87,87.32,221.59],[188.65,90.06,224.59],[187.34,92.76,227.59],[185.95,95.42,230.59],[184.48,98.03,233.59],[182.93,100.6,236.59],[181.3,103.12,239.59],[179.6,105.59,242.59],[177.82,108.0,245.59],[175.97,110.36,248.59],[174.04,112.66,251.59],[172.05,114.9,254.59],[169.99,117.08,257.59],[167.86,119.2,260.59],[165.67,121.25,263.59],[163.41,123.23,266.59],[161.1,125.14,269.59],[158.73,126.97,272.59],[156.3,128.74,275.59],[153.83,130.43,278.59],[151.3,132.04,281.59],[148.72,133.58,284.59],[146.09,135.03,287.59],[143.43,136.4,290.59],[140.72,137.69,293.59],[137.97,138.9,296.59],[135.19,140.02,299.59],[132.38,141.06,302.59],[129.53,142.01,305.59],[126.66,142.87,308.59],[123.76,143.65,311.59],[120.84,144.33,314.59],[117.9,144.92,317.59],[114.94,145.43,320.59],[111.97,145.84,323.59],[108.99,146.16,326.59],[106.0,146.39,329.59],[103.0,146.53,332.59],[100.0,146.58,335.59],[97.0,146.53,338.59],[94.0,146.39,341.59],[91.01,146.16,344.59],[88.03,145.84,347.59],[85.06,145.43,350.59],[82.1,144.92,353.59],[79.16,144.33,356.59],[76.24,143.65,359.59],[73.34,142.87,362.59],[70.47,142.01,365.59],[67.62,141.06,368.59],[64.81,140.02,371.59],[62.03,138.9,374.59],[59.28,137.69,377.59],[56.57,136.4,380.59],[53.91,135.03,383.59],[51.28,133.58,386.59],[48.7,132.04,389.59],[46.17,130.43,392.59],[43.7,128.74,395.59],[41.27,126.97,398.59],[38.9,125.14,401.59],[36.59,123.23,404.59],[34.33,121.25,407.59],[32.14,119.2,410.59],[30.01,117.08,413.59],[27.95,114.9,416.59],[25.96,112.66,419.59],[24.03,110.36,422.59],[22.18,108.0,425.59],[20.4,105.59,428.59],[18.7,103.12,431.59],[17.07,100.6,434.59],[15.52,98.03,437.59],[14.05,95.42,440.59],[12.66,92.76,443.59],[11.35,90.06,446.59],[10.13,87.32,449.59],[8.99,84.54,452.59],[7.93,81.74,455.59],[6.97,78.9,458.59],[6.11,76.02,461.59],[5.41,73.11,464.58],[4.95,70.16,467.57],[4.8,67.19,470.55],[5.0,64.21,473.53],[5.53,61.28,476.51],[6.41,58.43,479.49],[7.6,55.7,482.47],[9.1,53.13,485.46],[10.88,50.74,488.44],[12.93,48.58,491.42],[15.22,46.67,494.4],[17.71,45.03,497.38],[20.37,43.69,500.36],[23.17,42.67,503.34],[26.07,41.98,506.32],[29.03,41.62,509.31],[32.01,41.61,512.29],[34.97,41.94,515.27],[37.87,42.61,518.25],[40.68,43.61,521.23],[43.35,44.93,524.21],[45.86,46.54,527.19],[48.19,48.41,530.18],[50.39,50.44,533.18],[52.53,52.54,536.18],[54.66,54.66,539.18],[56.78,56.78,542.18],[58.9,58.9,545.18],[61.02,61.02,548.18],[63.14,63.14,551.18],[65.26,65.26,554.18],[67.39,67.39,557.18],[69.51,69.51,560.18],[71.63,71.63,563.18],[73.75,73.75,566.18],[75.87,75.87,569.18],[77.99,77.99,572.18],[80.11,80.11,575.18],[82.24,82.24,578.18],[84.36,84.36,581.18],[86.48,86.48,584.18],[88.6,88.6,587.18],[90.72,90.72,590.18],[92.84,92.84,593.18],[94.96,94.96,596.18],[97.09,97.09,599.18],[99.21,99.21,602.18],[101.33,101.33,605.18],[103.45,103.45,608.18],[105.57,105.57,611.18],[107.69,107.69,614.18],[109.81,109.81,617.18],[111.94,111.94,620.18],[114.06,114.06,623.18],[116.18,116.18,626.18],[118.3,118.3,629.18],[120.42,120.42,632.18],[122.54,122.54,635.18],[124.66,124.66,638.18],[126.79,126.79,641.18],[128.91,128.91,644.18],[131.03,131.03,647.18],[133.15,133.15,650.18],[135.27,135.27,653.18],[137.39,137.39,656.18],[139.51,139.51,659.18],[141.64,141.64,662.18],[143.76,143.76,665.18],[145.88,145.88,668.18],[148,148,671.18]],"salt":[180.355,219.435,260.574,410.61,451.749,490.829],"letters":[["M4.75 -41.75 V18 M4.75 -23.25 A18.5 18.5 0 1 1 41.75 -23.25 A18.5 18.5 0 1 1 4.75 -23.25",null],["M58.75 -23.25 H95.75 A18.5 18.5 0 1 0 87.60 -7.91",null],["M114.75 -41.75 V-4.75 M114.75 -23.25 A18.5 18.5 0 0 1 133.25 -41.75",null],["M146.75 -23.25 H183.75 A18.5 18.5 0 1 0 175.60 -7.91",null],["M230.87 -36.78 A18.5 18.5 0 1 0 230.87 -9.72",null],["M248.37 -41.75 V-4.75",248.37]],"stroke":9.5,"apps":{"home":{"line":"M52 98L100 56L117 71M64 90V146H136V117","gap":["M117 71L148 98","M136 117V90"],"whole":"M52 98L100 56L148 98M64 90V146H136V90","dot":[139,90],"status":[100,118]},"safe":{"line":"M76 90V74a24 24 0 0 1 48 0V90H70a14 14 0 0 0-14 14V136a14 14 0 0 0 14 14H130a14 14 0 0 0 14-14V117","gap":["M124 90H130a14 14 0 0 1 9.9 4.1","M144 117V104a14 14 0 0 0-4.1-9.9"],"whole":"M70 90H130a14 14 0 0 1 14 14V136a14 14 0 0 1-14 14H70a14 14 0 0 1-14-14V104a14 14 0 0 1 14-14ZM76 90V74a24 24 0 0 1 48 0V90","dot":[149,91],"status":[100,120]},"notes":{"line":"M112 52H70a14 14 0 0 0-14 14V132a14 14 0 0 0 14 14H122L144 124V86M144 124H128a6 6 0 0 0-6 6V146","gap":["M112 52H130a14 14 0 0 1 9.9 4.1","M144 86V66a14 14 0 0 0-4.1-9.9"],"whole":"M70 52H130a14 14 0 0 1 14 14V124L122 146H70a14 14 0 0 1-14-14V66a14 14 0 0 1 14-14ZM144 124H128a6 6 0 0 0-6 6V146","dot":[138,58],"status":[98,96]}},"size":1.6,"mark":0.6400000000000001,"left":60.666,"base":172,"x":521.574,"y":134.8,"end":4.767,"tC":0.653,"V":385,"TOT":671.184,"SHORT":39.502,"LAST":535.177,"DOT":121.506,"A":214.595,"B":456.589,"L1":138.506,"L2":532.678,"T0":0.12,"TS":1.793,"TE":3.551,"OV":0.34};
const STATUS = ["default", "ok", "offline", "loading", "updating", "warning", "error", "paused"];
const CSS = `
:host{display:inline-block;width:12em;vertical-align:middle;--i:var(--perecix-ink,#141414);--d:var(--perecix-dot,#1FA971)}
:host([variant]:not([variant=logo])){width:3em}
:host([hidden]){display:none}
@media(prefers-color-scheme:dark){:host(:not([theme=light])){--i:var(--perecix-ink,#F2F2EF);--d:var(--perecix-dot,#3CCB8B)}}
:host([theme=dark]){--i:var(--perecix-ink,#F2F2EF);--d:var(--perecix-dot,#3CCB8B)}
svg{display:block;width:100%;height:auto;overflow:visible}
.l{fill:none;stroke:var(--i);stroke-linecap:round;stroke-linejoin:round}
.i{fill:var(--i)}.d{fill:var(--d)}.r{fill:none;stroke:var(--d)}.g{fill:#8D8F8C}
.w{fill:#E9A32B}.e{fill:#E04545}
.t path{transition:fill .35s}.t{transition:opacity .35s}.f{opacity:.25}
.s{animation:s 1.1s linear infinite}.b{animation:b 1.2s infinite}.b1{animation-delay:.2s}.b2{animation-delay:.4s}
@keyframes s{to{transform:rotate(360deg)}}@keyframes b{50%{opacity:.25}}
@media(prefers-reduced-motion:reduce){.s,.b{animation:none}.t,.t path{transition:none}}`;

const {sin, cos, exp, max, min, PI} = Math;
const lerp = (a, b, k) => a + (b - a) * k;
const smooth = (t, a, b) => { const x = max(0, min(1, (t - a) / (b - a))); return x * x * x * (x * (6 * x - 15) + 10); };
const f = n => +n.toFixed(2);
const on = v => v !== null && v !== false && v !== "false";

function make(tag, attrs = {}, ...inside) {
  const e = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  e.append(...inside);
  return e;
}

/* the rope of the pretzel: G.rope holds x, y and the length so far for every point */
function at(s) {
  const p = G.rope; let a = 0, b = p.length - 1;
  while (b - a > 1) { const m = (a + b) >> 1; p[m][2] <= s ? a = m : b = m; }
  const k = max(0, min(1, (s - p[a][2]) / (p[b][2] - p[a][2])));
  return [lerp(p[a][0], p[b][0], k), lerp(p[a][1], p[b][1], k), a];
}
function piece(lo, hi, from, head) {
  const a = max(from, lo), b = min(head, hi);
  if (b - a <= .05) return "";
  const p = at(a), q = at(b), pts = [p, ...G.rope.slice(p[2] + 1, q[2] + 1), q];
  return "M" + pts.map(v => f(v[0]) + " " + f(v[1])).join("L");
}
function travel(t, t0, up, dist, down) {   // smooth start and stop, even speed between
  t -= t0; const V = G.V, full = dist / V - (up + down) / 2, I = (x, d) => V * (x / 2 - d * sin(PI * x / d) / (2 * PI));
  if (t <= 0) return 0;
  if (t < up) return I(t, up);
  if (t < up + full) return V * (up / 2 + t - up);
  const z = t - up - full;
  return z < down ? V * (up / 2 + full + down / 2) - I(down - z, down) : dist;
}

const STILL = "M52 52L148 148M52 148L80 120";

/* The dot. Every status is three rounded shapes that may lie on each other, so any status can turn into any other.
   A shape: the corners of its core, how far the rounding goes around it, and the radius of its hole. */
const round = (x, r, hole = 0) => ({x, core: [[0, 0]], r, hole});
const bar = x => ({x, core: [[-1, -11], [1, -11], [1, 11], [-1, 11]], r: 4, hole: 0});
const all = shape => [shape, shape, shape];
const LOOK = {   // shapes, colour, faint, arc
  default: [all(round(0, 13)), "d"],
  ok: [all(round(0, 17)), "d"],
  offline: [all(round(0, 16, 10)), "g"],
  loading: [all(round(0, 16.5, 9.5)), "d", true, 1],
  updating: [[round(-17, 6.5), round(0, 6.5), round(17, 6.5)], "d"],
  warning: [all({x: 0, core: [[0, -14], [15, 12], [-15, 12]], r: 3.5, hole: 0}), "w"],
  error: [all({x: 0, core: [[0, -11.3], [11.3, 0], [0, 11.3], [-11.3, 0]], r: 6, hole: 0}), "e"],
  paused: [[bar(-9), bar(9), bar(9)], "g"],
};
const RAYS = 72, TURN = .7;   // points of an outline, seconds of a change

function distance(core, x, y) {   // from a point to a convex core, negative inside
  if (core.length === 1) return Math.hypot(x, y);
  let near = Infinity, inside = true;
  core.forEach(([ax, ay], i) => {
    const [bx, by] = core[(i + 1) % core.length], ex = bx - ax, ey = by - ay, k = max(0, min(1, ((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey)));
    near = min(near, Math.hypot(x - ax - k * ex, y - ay - k * ey));
    if (ex * (y - ay) - ey * (x - ax) < 0) inside = false;
  });
  return inside ? -near : near;
}
const outline = ({x, core, r, hole}) => {   // [radius of the hole, centre, x, y, x, y, ...]
  const o = [hole, x];
  for (let i = 0; i < RAYS; i++) {
    const a = 2 * PI * i / RAYS, c = cos(a), s = sin(a); let lo = 0, hi = 40;
    for (let n = 0; n < 24; n++) { const m = (lo + hi) / 2; distance(core, m * c, m * s) < r ? lo = m : hi = m; }
    o.push(x + lo * c, lo * s);
  }
  return o;
};
const cache = {}, outlines = status => cache[status] ??= LOOK[status][0].map(outline);
const spring = t => t < 1 ? 1 - exp(-7 * t) * (cos(7 * t) + sin(7 * t)) : 1;   // starts softly, goes a little too far, then back

class Dot {
  #raf = 0; #blobs = [0, 1, 2].map(() => make("path")); #shapes = make("g", {class: "t"}, ...this.#blobs); #now;
  #arc = make("path", {d: "M0 -13A13 13 0 0 1 13 0", class: "r", "stroke-width": 7, "stroke-linecap": "round", pathLength: 1});
  #turn = make("g", {}, this.#arc);
  #inner = make("g", {}, this.#shapes, this.#turn); #gap = []; #line; #app; #rest = [0, 0];
  /* app: at rest its dot sits in the gap of its line; for a status it goes inside, and the line closes behind it */
  constructor(status, attrs, app) {
    this.g = make("g", {...attrs, part: "dot"}, this.#inner);
    if (app) {
      this.#rest = [app.dot[0] - app.status[0], app.dot[1] - app.status[1]];
      this.#gap = app.gap.map(d => make("path", {d, class: "l", "stroke-width": 13, pathLength: 1}));
      this.#app = app; this.#line = make("path", {class: "l", "stroke-width": 13});
      this.lines = make("g", {}, this.#line, ...this.#gap);
    }
    this.to(status, false);
  }
  #goal(status) {
    const rest = status === "default";
    return {o: outlines(status), arc: LOOK[status][3] ?? 0, seen: [1, 1, 1], at: rest ? this.#rest : [0, 0], shut: rest ? 0 : 1};
  }

  to(status, move = true) {
    const [, colour, faint, arc = 0] = LOOK[status], goal = this.#goal(status);
    const from = this.#now && {...this.#now, seen: this.#blobs.map(b => +getComputedStyle(b).opacity)};
    cancelAnimationFrame(this.#raf); this.#raf = 0;
    this.#shapes.setAttribute("class", faint ? "t f" : "t");
    this.#blobs.forEach(b => b.setAttribute("class", colour));
    if (arc) this.#turn.setAttribute("class", "s");
    const end = () => {
      this.#raf = 0; this.#draw(goal);
      if (!arc) this.#turn.removeAttribute("class");
      if (status === "updating") this.#blobs.forEach((b, i) => { b.removeAttribute("opacity"); b.setAttribute("class", `${colour} b b${i}`); });
    };
    if (!move || !from) { end(); return; }
    let start;
    const step = now => {
      start ??= now; const t = (now - start) / 1000 / TURN;
      if (t >= 1) { end(); return; }
      this.#draw(mix(from, goal, t)); this.#raf = requestAnimationFrame(step);
    };
    this.#draw(from); this.#raf = requestAnimationFrame(step);
  }
  /** One picture of a change, for tests: t from 0 to 1. */
  static between(a, b, t, name) {
    const app = G.apps[name], dot = new Dot(b, {transform: `translate(${app.status})`}, app);
    dot.#draw(mix(dot.#goal(a), dot.#goal(b), t)); return dot;
  }
  #draw(v) {
    this.#now = v; this.#inner.setAttribute("transform", `translate(${f(v.at[0])} ${f(v.at[1])})`);
    for (const g of this.#gap) { g.setAttribute("stroke-dasharray", `${f(v.shut)} 2`); g.setAttribute("opacity", v.shut < .02 || v.shut === 1 ? 0 : 1); }
    this.#line?.setAttribute("d", v.shut === 1 ? this.#app.whole : this.#app.line);
    this.#blobs.forEach((b, i) => {
      const [hole, x, ...p] = v.o[i]; let d = "M";
      for (let k = 0; k < p.length; k += 2) d += (k ? "L" : "") + f(p[k]) + " " + f(p[k + 1]);
      if (hole > .05) d += `ZM${f(x + hole)} 0A${f(hole)} ${f(hole)} 0 1 0 ${f(x - hole)} 0A${f(hole)} ${f(hole)} 0 1 0 ${f(x + hole)} 0`;
      b.setAttribute("d", d + "Z"); b.setAttribute("opacity", f(v.seen[i]));
    });
    this.#arc.setAttribute("stroke-dasharray", `${f(v.arc)} 2`); this.#arc.setAttribute("opacity", v.arc < .02 ? 0 : 1);
  }
}
function mix(a, b, t) {
  const k = spring(t), e = smooth(t, 0, .8), open = (v, w) => lerp(v, w, w > v ? smooth(t, .1, .6) : smooth(t, 0, .25));   // a ring closes before it splits
  return {o: a.o.map((p, i) => p.map((v, j) => j ? lerp(v, b.o[i][j], k) : open(v, b.o[i][0]))),
    arc: open(a.arc, b.arc), at: a.at.map((v, i) => lerp(v, b.at[i], k)),
    shut: lerp(a.shut, b.shut, b.shut > a.shut ? smooth(t, .18, .4) : smooth(t, 0, .22)), seen: a.seen.map((v, i) => lerp(v, b.seen[i], e))};
}

let sheet, count = 0;
const Base = globalThis.HTMLElement ?? class {};   // so that a server can import the file too

export class PerecixLogo extends Base {
  static between = Dot.between;
  static observedAttributes = ["variant", "status", "intro"];
  #root; #raf = 0; #played = false; #parts; #name; #dot;

  connectedCallback() {
    if (!this.#root) {
      this.#root = this.attachShadow({mode: "open"});
      try {
        if (!sheet) { sheet = new CSSStyleSheet(); sheet.replaceSync(CSS); }
        this.#root.adoptedStyleSheets = [sheet];
      } catch { const s = document.createElement("style"); s.textContent = CSS; this.#root.append(s); }
      for (const p of ["variant", "status", "theme", "intro"])   // set by a framework before the element was known
        if (Object.hasOwn(this, p)) { const v = this[p]; delete this[p]; this[p] = v; }
    }
    if (!this.hasAttribute("role")) this.setAttribute("role", "img");
    this.#label();
    if (this.intro && !this.#played) this.replay(); else if (!this.#raf) this.#still();
  }
  #label() {   // an aria-label given by the app stays
    const now = this.getAttribute("aria-label"), v = this.variant;
    if (now !== null && now !== this.#name) return;
    this.#name = G.apps[v] ? "Perecix " + v[0].toUpperCase() + v.slice(1) : "Perecix";
    this.setAttribute("aria-label", this.#name);
  }
  disconnectedCallback() { cancelAnimationFrame(this.#raf); this.#raf = 0; }
  attributeChangedCallback(name, before, now) {
    if (!this.#root || before === now) return;
    if (name === "intro") { if (on(now) && !on(before)) this.replay(); return; }
    if (name === "variant") {
      this.#label();
      if (this.#raf) { if (G.apps[this.variant]) { cancelAnimationFrame(this.#raf); this.#raf = 0; this.#over(); } else this.#moving(); }
    }
    if (this.#raf) return;   // the intro shows it at its end
    if (name === "status" && this.#dot) this.#dot.to(this.#look(), !matchMedia("(prefers-reduced-motion:reduce)").matches);
    else this.#still();
  }
  #look() { const s = this.status; return s === "default" && !G.apps[this.variant] ? "ok" : s; }   // the dot of the logo is the big one

  get variant() { const v = this.getAttribute("variant"); return v === "mark" || Object.hasOwn(G.apps, v) ? v : "logo"; }
  set variant(v) { this.#set("variant", v); }
  get status() { const s = this.getAttribute("status"); return STATUS.includes(s) ? s : "default"; }
  set status(v) { this.#set("status", v); }
  get theme() { return this.getAttribute("theme") ?? "auto"; }
  set theme(v) { this.#set("theme", v); }
  get intro() { return on(this.getAttribute("intro")); }
  set intro(v) { this.#set("intro", v === true ? "" : v); }
  #set(name, v) { v == null || v === false ? this.removeAttribute(name) : this.setAttribute(name, v); }

  /** Plays the intro from the start. "introend" is sent when it is over (almost at once if the user asked for less motion, and for the app icons, which do not move). */
  replay() {
    if (!this.isConnected) return;
    cancelAnimationFrame(this.#raf); this.#played = true;
    if (G.apps[this.variant] || matchMedia("(prefers-reduced-motion:reduce)").matches) { this.#still(); this.#raf = 0; setTimeout(() => this.#over(), 100); return; }   // later, so that the app is already listening
    this.#moving(); this.draw(0); let start;
    const step = now => {
      start ??= now; const t = (now - start) / 1000;
      if (t < G.end) { this.draw(t); this.#raf = requestAnimationFrame(step); return; }
      this.#raf = 0; this.#still(); this.#over();
    };
    this.#raf = requestAnimationFrame(step);
  }
  #over() { this.dispatchEvent(new CustomEvent("introend", {bubbles: true, composed: true})); }

  #show(mark) {
    const logo = this.variant === "logo", word = [], svg = make("svg", {viewBox: logo ? "40 40 540 190" : "0 0 200 200", "aria-hidden": "true"});
    if (logo) {
      for (const [d, dot] of G.letters) {
        const g = make("g", {}, make("path", {d, class: "l", "stroke-width": G.stroke}));
        if (dot) g.append(make("circle", {cx: dot, cy: -60.5, r: 6.6, class: "i"}));
        word.push(g);
      }
      svg.append(make("g", {transform: `translate(${G.left} ${G.base}) scale(${G.size})`}, ...word));
    }
    svg.append(mark);
    this.#root.querySelector("svg")?.remove(); this.#root.append(svg);
    return word;
  }
  #place(t) {
    if (this.variant === "mark") return "translate(0 0)";
    const s = smooth(t, G.TE - .5, G.TE + .5), k = lerp(.9, G.mark, s);
    return `translate(${f(lerp(310, G.x, s) - 100 * k)} ${f(lerp(150, G.y, s) - 100 * k)}) scale(${k.toFixed(4)})`;
  }
  #still() {
    this.#parts = null;
    const app = G.apps[this.variant];
    if (app) {
      this.#dot = new Dot(this.#look(), {transform: `translate(${app.status})`}, app);
      this.#show(make("g", {}, this.#dot.lines, this.#dot.g));
      return;
    }
    this.#show(make("g", {transform: this.#place(99)}, make("path", {d: STILL, class: "l", "stroke-width": 22}),
      (this.#dot = new Dot(this.#look(), {transform: `translate(138 62) scale(${19 / 17})`})).g));
  }
  #moving() {
    this.#dot = null;
    const id = "perecix" + ++count, box = {maskUnits: "userSpaceOnUse", x: -60, y: -60, width: 320, height: 320};
    const line = () => make("path", {class: "l", "stroke-width": 22}), gap = () => make("path", {fill: "none", stroke: "#000", "stroke-width": 33, "stroke-linejoin": "round"});
    const p = [line(), gap(), gap(), line(), line(), gap(), line()], hole = [...G.salt, G.DOT].map(() => make("circle", {fill: "#000"}));
    const mask = (n, ...what) => make("mask", {id: id + n, ...box}, make("rect", {x: -60, y: -60, width: 320, height: 320, fill: "#fff"}), ...what);
    const cut = (n, ...what) => make("g", {mask: `url(#${id + n})`}, ...what);
    const ring = make("circle", {cx: 138, cy: 62, class: "r", "stroke-width": 5}), dot = make("circle", {cx: 138, cy: 62, class: "d"});
    const mark = make("g", {}, make("defs", {}, mask("a", p[1], p[2]), mask("b", p[5]), mask("c", ...hole)),
      cut("c", cut("b", cut("a", p[0]), p[3], p[4]), p[6]), ring, dot);
    this.#parts = {p, hole, ring, dot, mark, word: this.#show(mark)};
  }
  /** One picture of the intro, t in seconds. */
  draw(t) {
    if (!this.#parts) this.#moving();
    const {p, hole, ring, dot, mark, word} = this.#parts, {TOT, SHORT, LAST, A, B, L1, L2, DOT, T0, TS, TE, OV, tC} = G;
    const h = travel(t, T0, .2, TOT, OV), tl = SHORT + travel(t, TS, OV, LAST - SHORT, .6), set = (e, k, v) => e.setAttribute(k, v);
    [[A, B, tl], [0, min(L1, SHORT), 0], [SHORT, L1, tl], [0, SHORT, 0], [SHORT, A, tl], [L2, TOT, tl], [B, TOT, tl]]
      .forEach(([lo, hi, from], i) => set(p[i], "d", t > T0 ? piece(lo, hi, from, h) : ""));
    G.salt.forEach((s, i) => { const [x, y] = at(s); set(hole[i], "cx", f(x)); set(hole[i], "cy", f(y)); set(hole[i], "r", f(3.3 * smooth(h - s, 8, 45) * smooth(s - tl, 10, 45))); });
    const w = t - tC, z = t - TE, seen = smooth(w, 0, .12);
    let r = w > 0 ? lerp(3.3, 19, 1 - exp(-7 * w) * cos(15 * w)) : 3.3 * smooth(h - DOT, 8, 45), wave = 0;
    if (w > 0 && z > 0) r += 3.2 * sin(PI * min(1, z / .32));
    for (const t0 of [tC + .12, TE + .02]) {
      const u = (t - t0) / .75;
      if (u > 0 && u < 1) { wave = .55 * (1 - u) ** 1.5; set(ring, "r", f(lerp(17, 46, 1 - (1 - u) ** 2.5))); }
    }
    const last = hole[hole.length - 1]; set(last, "cx", 138); set(last, "cy", 62); set(last, "r", seen < 1 ? f(r) : 0);
    set(ring, "opacity", wave.toFixed(3)); set(dot, "r", f(r)); set(dot, "opacity", seen.toFixed(3)); set(mark, "transform", this.#place(t));
    word.forEach((g, i) => { const a = TE - .12 + i * .07; set(g, "opacity", smooth(t, a, a + .42).toFixed(3)); });
  }
}

if (globalThis.customElements && !customElements.get("perecix-logo")) customElements.define("perecix-logo", PerecixLogo);
