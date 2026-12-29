// Drawing kit for the backgrounds: every helper returns SVG text. No people, no animals, no lettering.
export const f = (v) => +(+v).toFixed(1);
export const rng = (s) => () => ((s = (s * 16807) % 2147483647) - 1) / 2147483646;

export function kit(id, w, h) {
  let n = 0;
  const defs = [];
  const uid = () => `${id}-${n++}`;
  const stops = (a) => a.map(([o, c, op]) => `<stop offset="${o}" stop-color="${c}"${op == null ? "" : ` stop-opacity="${op}"`}/>`).join("");
  const k = {
    w, h, m: w / 2, tall: h > w, defs, uid,
    def: (make) => { const i = uid(); defs.push(make(i)); return `url(#${i})`; },
    lin: (a, x2 = 0, y2 = 1) => k.def((i) => `<linearGradient id="${i}" x1="0" y1="0" x2="${x2}" y2="${y2}">${stops(a)}</linearGradient>`),
    rad: (a) => k.def((i) => `<radialGradient id="${i}">${stops(a)}</radialGradient>`),
    blur: (r) => k.def((i) => `<filter id="${i}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="${r}"/></filter>`),
    fill: (paint) => `<rect width="${w}" height="${h}" fill="${paint}"/>`,
    sky: (a) => k.fill(k.lin(a)),
    glow: (x, y, r, c, op = 0.6) => `<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="${k.rad([[0, c, op], [0.35, c, op * 0.38], [1, c, 0]])}"/>`,
    // Paper grain and soft edges are cheap to add in the app but slow as SVG filters.
    grain: (op = 0.14) => { k.noise = op; return ""; },
    // a disc or ellipse with a blurred edge (b = how soft), without a blur filter
    soft(x, y, rx, ry, c, op, b) {
      const m = Math.min(rx, ry), R = m + 2 * b, e = (v) => Math.max(0, (m + v * b) / R), out = (r) => r === m ? R : r * (R / m) ** 0.6;
      return `<ellipse cx="${f(x)}" cy="${f(y)}" rx="${f(out(rx))}" ry="${f(out(ry))}" fill="${k.rad([[0, c, op], [e(-1.4), c, op * 0.92], [e(-0.7), c, op * 0.76], [e(0), c, op / 2], [e(0.7), c, op * 0.24], [e(1.4), c, op * 0.08], [1, c, 0]])}"/>`;
    },
    // a wide band of mist
    band(y, ht, c, op, b) {
      const T = ht + 4 * b, at = (v) => (v + 2 * b) / T, q = [[-2, 0], [-1, 0.16], [0, 0.5], [1, 0.84], [2, 1]];
      return `<rect y="${f(y - 2 * b)}" width="${w}" height="${f(T)}" fill="${k.lin([...q.map(([d, o]) => [at(d * b), c, op * o]), ...q.map(([d, o]) => [at(ht - d * b), c, op * o]).reverse()].sort((a, b) => a[0] - b[0]))}"/>`;
    },
    stars(count, maxY, seed = 7, c = "#fff") {
      const r = rng(seed); let s = "";
      for (let i = 0; i < count; i++) { const y = r() ** 1.5 * maxY; s += `<circle cx="${f(r() * w)}" cy="${f(y)}" r="${f(0.6 + r() ** 5 * 2)}" opacity="${f((0.25 + r() * 0.75) * (1 - (y / maxY) * 0.8) + 0.05)}"/>`; }
      return `<g fill="${c}">${s}</g>`;
    },
    // p = how much is lit: .1 thin crescent, 1 full
    moon(x, y, r, p = 0.14, c = "#fbeec5", tilt = 28, dark = "#ffffff") {
      if (globalThis.MOON) [x, y] = globalThis.MOON;
      const rx = r * Math.abs(1 - 2 * p), lit = `M0 ${-r}A${r} ${r} 0 0 1 0 ${r}A${f(rx)} ${r} 0 0 ${p < 0.5 ? 0 : 1} 0 ${-r}Z`;
      const clip = uid(); defs.push(`<clipPath id="${clip}"><path d="${lit}"/></clipPath>`);
      const sea = [[-0.35, -0.35, 0.28], [-0.05, -0.5, 0.17], [0.3, -0.22, 0.22], [-0.42, 0.12, 0.24], [0.12, 0.08, 0.13], [0.5, 0.15, 0.12], [-0.12, 0.45, 0.16]].map(([a, b, q]) => `<circle cx="${f(a * r)}" cy="${f(b * r)}" r="${f(q * r)}"/>`).join("");
      return k.glow(x, y, r * 3.4, c, 0.34) + `<g transform="translate(${f(x)} ${f(y)}) rotate(${tilt})"><circle r="${r}" fill="${dark}" opacity=".07"/><path d="${lit}" fill="${c}"/><g clip-path="url(#${clip})" fill="#8d7c58" opacity=".22" filter="${k.blur(r * 0.045)}">${sea}</g></g>`;
    },
    // soft rolling land from y down to the bottom
    hills(y, amp, seed, paint, waves = 2.2) {
      const r = rng(seed), a = r() * 6, b = r() * 6, g = r() * 6; let d = `M-5 ${h + 5}`;
      for (let x = -5; x <= w + w / 30; x += w / 60) { const t = (x / 1600) * 6.28; d += `L${f(x)} ${f(y - amp * (0.55 * Math.sin(t * waves * 0.5 + a) + 0.3 * Math.sin(t * waves + b) + 0.15 * Math.sin(t * waves * 2.3 + g)))}`; }
      return `<path d="${d}V${h + 5}Z" fill="${paint}"/>`;
    },
    peaks(y, amp, seed, paint, step = 46) {
      const r = rng(seed); let d = `M-60 ${h + 5}V${y}`, up = true;
      for (let x = -60; x < w + step * 3; x += step * (0.5 + r())) { d += `L${f(x)} ${f(y - (up ? 0.45 + r() * 0.55 : r() * 0.4) * amp)}`; up = !up; }
      return `<path d="${d}V${h + 5}Z" fill="${paint}"/>`;
    },
    // a dune with a sharp crest: lit side and shaded side
    dune(x, y, wd, ht, lit, shade, lean = 0.55) {
      const l = x - wd * lean, r = x + wd * (1 - lean), b = h + 10;
      return `<path d="M${f(l)} ${b}V${f(y + ht)}C${f(l + wd * 0.25)} ${f(y + ht * 0.8)} ${f(x - wd * 0.12)} ${f(y + ht * 0.1)} ${f(x)} ${f(y)}C${f(x + wd * 0.1)} ${f(y + ht * 0.16)} ${f(r - wd * 0.2)} ${f(y + ht * 0.85)} ${f(r)} ${f(y + ht)}V${b}Z" fill="${lit}"/><path d="M${f(x)} ${f(y)}C${f(x + wd * 0.1)} ${f(y + ht * 0.16)} ${f(r - wd * 0.2)} ${f(y + ht * 0.85)} ${f(r)} ${f(y + ht)}V${b}H${f(x - wd * 0.2)}C${f(x + wd * 0.06)} ${f(y + ht * 1.3)} ${f(x - wd * 0.1)} ${f(y + ht * 0.55)} ${f(x)} ${f(y)}Z" fill="${shade}"/>`;
    },
    cloud(x, y, s, paint, op = 1, seed = 5) {
      const r = rng(seed); let c = "";
      for (let i = 0; i < 11; i++) { const t = i / 10 - 0.5; c += `<ellipse cx="${f(t * 260)}" cy="${f(-(0.25 - t * t) * 130 * (0.6 + r() * 0.6))}" rx="${f(34 + r() * 26)}" ry="${f(24 + (0.25 - t * t) * 90)}"/>`; }
      return `<g transform="translate(${f(x)} ${f(y)}) scale(${s})" fill="${paint}" opacity="${op}">${c}<rect x="-165" y="-14" width="330" height="36" rx="18"/></g>`;
    },
  };
  return k;
}

// ---- buildings -------------------------------------------------------------
export const box = (x, y, w, h) => `M${f(x)} ${f(y)}h${f(w)}v${f(h)}h${f(-w)}z`;
export const onion = (x, y, r) => `M${f(x - r * 0.84)} ${f(y)}C${f(x - r * 1.3)} ${f(y - r * 0.72)} ${f(x - r * 0.5)} ${f(y - r * 1.12)} ${f(x)} ${f(y - r * 1.7)}C${f(x + r * 0.5)} ${f(y - r * 1.12)} ${f(x + r * 1.3)} ${f(y - r * 0.72)} ${f(x + r * 0.84)} ${f(y)}Z`;
export const half = (x, y, r, k = 0.86) => `M${f(x - r)} ${f(y)}A${f(r)} ${f(r * k)} 0 0 1 ${f(x + r)} ${f(y)}Z`;
export const arch = (x, y, w, h) => `M${f(x - w / 2)} ${f(y)}V${f(y - h + w * 0.62)}Q${f(x - w / 2)} ${f(y - h + w * 0.2)} ${f(x)} ${f(y - h)}Q${f(x + w / 2)} ${f(y - h + w * 0.2)} ${f(x + w / 2)} ${f(y - h + w * 0.62)}V${f(y)}Z`;
export const finial = (x, y, s, c) => `<path d="M${f(x - 1.3 * s)} ${f(y + 4 * s)}V${f(y - 20 * s)}h${f(2.6 * s)}V${f(y + 4 * s)}Z" fill="${c}"/><circle cx="${f(x)}" cy="${f(y - 8 * s)}" r="${f(3.6 * s)}" fill="${c}"/><path transform="translate(${f(x)} ${f(y - 27 * s)}) scale(${s})" d="M-5.6 -5.6A8 8 0 1 0 5.6 -5.6A6.6 6.6 0 1 1 -5.6 -5.6Z" fill="${c}"/>`;

export function mosque(x, b, s, c, lit, { gold = c, style = "onion", rim } = {}) {
  let p = "", top = "", win = "";
  const tower = (dx, ht, r) => {
    const X = x + dx * s, T = b - ht * s, q = r * s;
    p += `M${f(X - q * 1.15)} ${b}L${f(X - q * 0.85)} ${f(T)}H${f(X + q * 0.85)}L${f(X + q * 1.15)} ${b}Z`;
    for (const t of style === "ottoman" ? [0.52, 0.74, 0.92] : [0.45, 0.74]) { const y = b - ht * s * t; p += `M${f(X - q * 1.9)} ${f(y - q * 0.7)}H${f(X + q * 1.9)}L${f(X + q)} ${f(y + q * 0.9)}H${f(X - q)}Z`; }
    if (style === "ottoman") { p += `M${f(X - q)} ${f(T)}L${f(X)} ${f(T - q * 7)}L${f(X + q)} ${f(T)}Z`; top += finial(X, T - q * 7, 0.6 * s, gold); }
    else { p += box(X - q * 1.6, T - q * 0.4, q * 3.2, q * 0.8) + box(X - q * 0.75, T - q * 2.4, q * 1.5, q * 2.2) + onion(X, T - q * 2.3, q * 1.25); top += finial(X, T - q * 4.3, 0.6 * s, gold); }
  };
  const row = (x0, x1, y, w, ht, n) => { for (let i = 0; i < n; i++) win += arch(x + (x0 + ((x1 - x0) * (i + 0.5)) / n) * s, y, w * s, ht * s); };
  if (style === "ottoman") {
    p += box(x - 210 * s, b - 88 * s, 420 * s, 90 * s) + box(x - 112 * s, b - 136 * s, 224 * s, 50 * s) + half(x, b - 136 * s, 108 * s, 0.92);
    for (const d of [-1, 1]) p += half(x + d * 118 * s, b - 88 * s, 62 * s) + half(x + d * 180 * s, b - 88 * s, 30 * s) + box(x + d * 116 * s - 7 * s, b - 156 * s, 14 * s, 70 * s) + half(x + d * 116 * s, b - 156 * s, 8 * s, 1.3);
    top += finial(x, b - 235 * s, 1.1 * s, gold);
    tower(-246, 300, 8); tower(246, 300, 8); tower(-196, 236, 7); tower(196, 236, 7);
    row(-92, 92, b - 104 * s, 11, 22, 9); row(-200, 200, b - 14 * s, 15, 38, 13);
  } else {
    p += box(x - 196 * s, b - 92 * s, 392 * s, 94 * s) + box(x - 62 * s, b - 128 * s, 124 * s, 128 * s) + box(x - 54 * s, b - 146 * s, 108 * s, 20 * s) + onion(x, b - 144 * s, 62 * s);
    for (let i = 0; i < 28; i++) p += box(x + (-195 + i * 14.1) * s, b - 99 * s, 8 * s, 8 * s);
    for (const d of [-1, 1]) for (const [dx, r] of [[98, 27], [156, 22]]) { p += box(x + (d * dx - r * 0.9) * s, b - 106 * s, r * 1.8 * s, 16 * s) + onion(x + d * dx * s, b - 105 * s, r * s); top += finial(x + d * dx * s, b - (105 + r * 1.68) * s, 0.55 * s, gold); }
    top += finial(x, b - 248 * s, 1.1 * s, gold);
    tower(-226, 252, 11); tower(226, 252, 11);
    row(-184, -70, b - 12 * s, 17, 50, 4); row(70, 184, b - 12 * s, 17, 50, 4); win += arch(x, b, 46 * s, 96 * s);
  }
  return `<path d="${p}" fill="${c}"${rim ? ` stroke="${rim}" stroke-width="1.4"` : ""}/>${top}${lit ? `<path d="${win}" fill="${lit}"/>` : ""}`;
}

export function city(k, b, c, lit, seed, { lo = 40, hi = 130, minarets = 0.12, domes = 0.3 } = {}) {
  const r = rng(seed); let p = "", win = "";
  for (let x = -20; x < k.w + 20;) {
    const w = 44 + r() * 70, h = lo + r() * (hi - lo), t = b - h, kind = r();
    p += box(x, t, w + 1, k.h - t + 5);
    if (kind < domes) p += half(x + w / 2, t + 1, w * 0.34, 1.05) + box(x + w / 2 - 1, t - w * 0.36 - 12, 2, 14);
    else if (kind < domes + minarets) { const X = x + w * 0.5; p += box(X - 6, t - 92, 12, 94) + box(X - 11, t - 62, 22, 6) + box(X - 10, t - 94, 20, 5) + onion(X, t - 94, 9); }
    else if (kind > 0.8) p += box(x + w * 0.6, t - 14, w * 0.26, 15);
    if (lit) for (let i = 0; i < 4; i++) if (r() > 0.45) win += `<path d="${arch(x + 12 + r() * (w - 24), t + 34 + r() * Math.max(10, h - 30), 8, 14)}" opacity="${f(0.45 + r() * 0.55)}"/>`;
    x += w;
  }
  return `<path d="${p}" fill="${c}"/>${lit ? `<g fill="${lit}">${win}</g>` : ""}`;
}

// ---- plants ----------------------------------------------------------------
export function palm(x, b, ht, bend, c, seed = 3) {
  const r = rng(seed), tx = x + bend, ty = b - ht, tw = Math.max(3, ht * 0.03), N = 11; let leaf = "", rib = "";
  for (let i = 0; i < N; i++) {
    // fronds fan out from the crown; the outer ones hang
    const a = Math.PI * (1.12 - (1.24 * i) / (N - 1)) + (r() - 0.5) * 0.14, L = ht * (0.36 + r() * 0.08), C = Math.cos(a), S = Math.sin(a);
    const ex = tx + C * L, ey = ty - S * L * 0.72 + L * (0.12 + 0.34 * C * C), cx = tx + C * L * 0.5 - S * L * 0.02, cy = ty - S * L * 0.62 - L * 0.16;
    rib += `M${f(tx)} ${f(ty)}Q${f(cx)} ${f(cy)} ${f(ex)} ${f(ey)}`;
    for (let j = 1; j < 17; j++) {
      const t = j / 17, X = (1 - t) ** 2 * tx + 2 * (1 - t) * t * cx + t * t * ex, Y = (1 - t) ** 2 * ty + 2 * (1 - t) * t * cy + t * t * ey;
      const dx = 2 * (1 - t) * (cx - tx) + 2 * t * (ex - cx), dy = 2 * (1 - t) * (cy - ty) + 2 * t * (ey - cy), q = Math.hypot(dx, dy) || 1, ux = dx / q, uy = dy / q, l = L * 0.21 * Math.sin(Math.PI * (0.18 + t * 0.74));
      for (const d of [-1, 1]) leaf += `M${f(X)} ${f(Y)}q${f(l * (ux * 0.5 - uy * d * 0.5))} ${f(l * (uy * 0.5 + ux * d * 0.5))} ${f(l * (ux * 0.85 - uy * d * 0.62))} ${f(l * (uy * 0.85 + ux * d * 0.62) + l * 0.3)}`;
    }
  }
  return `<path d="M${f(x - tw)} ${b + 6}Q${f(x + bend * 0.15 - tw * 0.6)} ${f(b - ht * 0.5)} ${f(tx - tw * 0.5)} ${f(ty)}h${f(tw)}Q${f(x + bend * 0.15 + tw)} ${f(b - ht * 0.5)} ${f(x + tw)} ${b + 6}Z" fill="${c}"/><circle cx="${f(tx)}" cy="${f(ty + tw * 0.4)}" r="${f(tw * 1.1)}" fill="${c}"/><g fill="none" stroke="${c}" stroke-linecap="round"><path d="${rib}" stroke-width="${f(tw * 0.5)}"/><path d="${leaf}" stroke-width="${f(Math.max(1.2, ht * 0.0105))}"/></g>`;
}
export const cypress = (x, b, ht, c) => `<path d="M${f(x)} ${f(b - ht)}C${f(x + ht * 0.05)} ${f(b - ht * 0.8)} ${f(x + ht * 0.13)} ${f(b - ht * 0.45)} ${f(x + ht * 0.09)} ${f(b - ht * 0.1)}Q${f(x)} ${f(b)} ${f(x - ht * 0.09)} ${f(b - ht * 0.1)}C${f(x - ht * 0.13)} ${f(b - ht * 0.45)} ${f(x - ht * 0.05)} ${f(b - ht * 0.8)} ${f(x)} ${f(b - ht)}Z" fill="${c}"/>`;
export function tree(x, b, s, c, seed = 4) {
  const r = rng(seed); let p = "";
  for (let i = 0; i < 15; i++) { const a = r() * 6.28, q = r() ** 0.6; p += `<circle cx="${f(x + Math.cos(a) * q * 58 * s)}" cy="${f(b - 104 * s + Math.sin(a) * q * 38 * s)}" r="${f((20 + r() * 15) * s)}"/>`; }
  return `<g fill="${c}"><path d="M${f(x - 6 * s)} ${b + 4}Q${f(x)} ${f(b - 40 * s)} ${f(x - 5 * s)} ${f(b - 90 * s)}h${f(10 * s)}Q${f(x + 3 * s)} ${f(b - 40 * s)} ${f(x + 8 * s)} ${b + 4}Z"/>${p}</g>`;
}

// ---- objects ---------------------------------------------------------------
export function lantern(k, x, y, s, { metal = "#b98a3a", glass = "#ffd98a", deep = "#e08a2c", glow = "#ffbf5e", cord = true } = {}) {
  const g = k.rad([[0, "#fff3cf"], [0.5, glass], [1, deep]]);
  return (cord ? `<path d="M${f(x)} -10V${f(y)}" stroke="${metal}" stroke-width="${f(1.6 * s)}"/>` : "") + k.glow(x, y + 88 * s, 190 * s, glow, 0.5) +
    `<g transform="translate(${f(x)} ${f(y)}) scale(${s})"><circle cy="6" r="7" fill="none" stroke="${metal}" stroke-width="3"/><path d="M0 12C6 26 22 28 30 44H-30C-22 28 -6 26 0 12Z" fill="${metal}"/><path d="M-36 44H36L31 54H-31Z" fill="${metal}"/><path d="M-30 54H30L40 88L28 130H-28L-40 88Z" fill="${g}"/><path d="M-30 54L-40 88L-28 130M30 54L40 88L28 130M-11 54L-15 88L-10 130M11 54L15 88L10 130M-40 88H40" fill="none" stroke="${metal}" stroke-width="3"/><path d="M-26 70L-15 88L-24 106M26 70L15 88L24 106M0 66L9 88L0 110L-9 88Z" fill="none" stroke="${metal}" stroke-width="1.8"/><path d="M-31 130H31L22 142H-22Z M-5 142H5L2 156H-2Z" fill="${metal}"/></g>`;
}
export const starPts = (x, y, R, r, n = 8, rot = 0) => Array.from({ length: n * 2 }, (_, i) => { const a = (Math.PI * i) / n - Math.PI / 2 + rot, q = i % 2 ? r : R; return `${f(x + q * Math.cos(a))},${f(y + q * Math.sin(a))}`; }).join(" ");
// eight-point star and cross, the classic tile: the stars touch, the crosses are what is left
export const KH = 0.7654; // inner / outer radius of two overlapped squares
export const khatam = (x, y, R) => starPts(x, y, R, R * 0.7654, 8);
export const starGrid = (k, t, draw) => k.def((i) => `<pattern id="${i}" width="${t}" height="${t}" patternUnits="userSpaceOnUse">${draw(t)}</pattern>`);
export const wrap = (k, body, title) => `<svg xmlns="http://www.w3.org/2000/svg" width="${k.w}" height="${k.h}" viewBox="0 0 ${k.w} ${k.h}" preserveAspectRatio="xMidYMax slice" role="img" aria-label="${title}"><defs>${k.defs.join("")}</defs>${body}</svg>`;
