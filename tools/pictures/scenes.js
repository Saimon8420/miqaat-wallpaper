import { f, rng, kit, box, onion, half, arch, finial, mosque, city, palm, cypress, tree, lantern, khatam, starGrid, starPts, wrap } from "./kit.js";

export const water = (k, y, c, seed = 9, n = 60) => { // short glints, wider as they come closer
  const r = rng(seed); let s = "";
  for (let i = 0; i < n; i++) { const t = r() ** 1.4, Y = y + 6 + t * (k.h - y), L = 14 + t * 90; s += `<rect x="${f(r() * k.w - L / 2)}" y="${f(Y)}" width="${f(L)}" height="${f(1 + t * 1.6)}" rx="1" opacity="${f(0.1 + r() * 0.35)}"/>`; }
  return `<g fill="${c}">${s}</g>`;
};
export const path = (k, x, y, c, wd = 50, seed = 4) => { // moonlight or sunlight on the water
  const r = rng(seed); let s = "";
  for (let i = 0; i < 34; i++) { const t = i / 33, L = wd * (0.5 + t * 1.9) * (0.5 + r() * 0.7); s += `<rect x="${f(x - L / 2 + (r() - 0.5) * wd * 0.7)}" y="${f(y + 4 + t ** 1.25 * (k.h - y))}" width="${f(L)}" height="${f(1.6 + t * 3.4)}" rx="2" opacity="${f(0.75 - t * 0.55)}"/>`; }
  return `<g fill="${c}">${s}</g>`;
};
export const mirror = (y, body, op = 0.35, k = 0.75) => `<g transform="translate(0 ${f(y * (1 + k))}) scale(1 ${-k})" opacity="${op}">${body}</g>`;
export const boat = (x, y, s, c, sail) => `<g transform="translate(${f(x)} ${f(y)}) scale(${s})"><path d="M-120 -26C-88 0 -60 8 0 8S88 0 128 -34C98 22 60 28 0 28S-96 20 -120 -26Z" fill="${c}"/><path d="M-46 8C-44 -24 34 -24 38 8Z" fill="${c}"/>${sail ? `<path d="M8 6V-150" stroke="${c}" stroke-width="4"/><path d="M-52 -138Q8 -152 66 -140Q80 -84 60 -34Q8 -44 -44 -32Q-62 -86 -52 -138Z" fill="${sail}"/><path d="M-57 -104Q8 -116 73 -106M-56 -68Q8 -80 71 -70" stroke="${c}" stroke-width="1.5" opacity=".35" fill="none"/>` : ""}</g>`;

export const SCENES = [
  ["dusk-city", "City at dusk", "dark", (k) => {
    const { w, h, m } = k, b = h - 34;
    return k.sky([[0, "#0a1130"], [0.45, "#182a5c"], [0.7, "#3d5f7f"], [0.84, "#c99a63"], [1, "#f2b45c"]]) + k.stars(k.tall ? 170 : 210, h * 0.6) + k.moon(w * 0.8, h * 0.2, 46) + k.glow(m, h, w * 0.5, "#ffc66b", 0.5) +
      city(k, h - 10, "#8d7168", null, 5, { lo: 60, hi: 170 }) + mosque(m, b, k.tall ? 1.15 : 1.3, "#0d1636", "#f3bd62", { gold: "#0d1636" }) +
      palm(w * (k.tall ? 0.08 : 0.17), b, 190, 26, "#0d1636", 3) + palm(w * (k.tall ? 0.94 : 0.84), b, 170, -30, "#0d1636", 8) + (k.tall ? "" : palm(w * 0.205, b, 130, -18, "#0d1636", 5) + palm(w * 0.88, b, 120, 16, "#0d1636", 9)) + k.hills(h - 46, 8, 3, "#0d1636");
  }],
  ["moonlit-dunes", "Moonlit dunes", "dark", (k) => {
    const { w, h } = k, y = h * (k.tall ? 0.74 : 0.62);
    return k.sky([[0, "#070b1c"], [0.5, "#142247"], [0.8, "#3b4d78"]]) + k.stars(260, y, 12) + k.moon(w * 0.72, h * 0.2, 62, 0.12) +
      k.dune(w * 0.25, y + 10, w * 1.0, 130, k.lin([[0, "#6f7fa8"], [1, "#2c3a63"]]), k.lin([[0, "#2b3862"], [1, "#1a2549"]])) + k.dune(w * 0.86, y + 44, w * 1.05, 130, k.lin([[0, "#7e8db5"], [1, "#27355e"]]), k.lin([[0, "#25325b"], [1, "#152043"]])) +
      k.dune(w * 0.46, y + 118, w * 1.5, 160, k.lin([[0, "#8a97bb"], [0.7, "#1c284d"]]), k.lin([[0, "#1c274c"], [1, "#0c1430"]]), 0.62) + k.grain(0.12);
  }],
  ["oasis", "Oasis at sunset", "warm", (k) => {
    const { w, h } = k, y = h * (k.tall ? 0.8 : 0.72), sx = w * 0.34, trees = [[0.62, 230, 34, 3], [0.68, 300, -26, 5], [0.735, 210, 30, 8], [0.8, 260, 40, 11], [0.86, 170, -14, 2]].map(([x, a, bend, s]) => palm(w * x, y + 4, a, bend, "#3a1526", s)).join("");
    return k.sky([[0, "#5b2a56"], [0.35, "#b5475a"], [0.6, "#ef8a55"], [0.76, "#ffd08a"]]) + k.glow(sx, y - 60, 460, "#ffe3a3", 0.75) + `<circle cx="${sx}" cy="${y - 62}" r="66" fill="#fff0c4"/>` +
      `<rect y="${y}" width="${w}" height="${h}" fill="${k.lin([[0, "#f4a468"], [0.5, "#a84a5c"], [1, "#4a2048"]])}"/>` + k.hills(y - 22, 30, 5, "#a14b55", 1.6).replace("V" + (h + 5) + "Z", `V${y}H-5Z`) + path(k, sx, y, "#ffe9b5", 80) + mirror(y, trees, 0.4) + trees + `<path d="M${w * 0.5} ${y + 8}Q${w * 0.72} ${y - 26} ${w + 10} ${y - 8}V${y + 12}Q${w * 0.76} ${y + 22} ${w * 0.5} ${y + 8}Z" fill="#3a1526"/>`;
  }],
  ["river-moon", "Mosque by the water", "dark", (k) => {
    const { w, h, m } = k, y = h * (k.tall ? 0.76 : 0.72), s = k.tall ? 1.35 : 1.25, x = k.tall ? m : w * 0.36, mq = mosque(x, y + 1, s, "#0a2230", "#ffcf7a", { style: "ottoman", gold: "#ffcf7a" }), mx = w * (k.tall ? 0.7 : 0.76);
    return k.sky([[0, "#04141f"], [0.5, "#0c3a4c"], [0.8, "#3f7f86"]]) + k.stars(170, h * 0.55, 21) + k.moon(mx, h * 0.24, 74, 1, "#fdf3d2", 0) + k.peaks(y + 6, 80, 8, "#1c5361", 90) + mq +
      `<rect y="${y}" width="${w}" height="${h}" fill="${k.lin([[0, "#2a6670"], [0.4, "#0e3a49"], [1, "#04161f"]])}"/>` + mirror(y, mq, 0.45, 0.7) + path(k, mx, y, "#fdeec0", 70) + water(k, y, "#bfe6e2");
  }],
  ["mountain-stars", "Mountains and stars", "dark", (k) => {
    const { w, h } = k, y = h * (k.tall ? 0.76 : 0.7), r = rng(31); let band = "", pines = "";
    for (let i = 0; i < 420; i++) { const t = r(), o = (r() + r() + r() - 1.5) * 150; band += `<circle cx="${f(w * (0.05 + t * 0.95) + o * 0.5)}" cy="${f(y * (1.0 - t * 1.05) + o)}" r="${f(0.5 + r() ** 4 * 1.6)}" opacity="${f(0.3 + r() * 0.6)}"/>`; }
    for (let x = -10, i = 0; x < w + 20; i++) { const a = 60 + r() * 95; for (let j = 0; j < 5; j++) pines += `M${f(x)} ${f(h - 20 - a + j * a * 0.17)}l${f(a * (0.08 + j * 0.035))} ${f(a * 0.27)}h${f(-a * (0.16 + j * 0.07))}z`; pines += box(x - 3, h - 30, 6, 40); x += 26 + r() * 40; }
    return k.sky([[0, "#080a24"], [0.5, "#27245a"], [0.78, "#7d5a8e"], [0.9, "#e3a08f"]]) + `<g transform="rotate(${f((-Math.atan2(y, w) * 180) / Math.PI)} ${w * 0.55} ${y * 0.48})">${k.soft(w * 0.55, y * 0.48, Math.hypot(w, y) * 0.55, 90, "#b79be0", 0.2, 46)}</g>` + k.stars(240, y, 3) + `<g fill="#fff">${band}</g>` +
      k.peaks(y, 200, 14, k.lin([[0, "#8a6b9c"], [1, "#6a5488"]]), 120) + k.peaks(y + 60, 170, 23, "#3f356b", 95) + k.peaks(y + 130, 130, 41, "#231f4a", 80) + `<path d="${pines}" fill="#0c0d29"/>` + k.hills(h - 40, 8, 4, "#0c0d29");
  }],
  ["fajr-mist", "Misty Fajr", "light", (k) => {
    const { w, h } = k, y = h * (k.tall ? 0.7 : 0.6), mist = (Y, op) => k.band(Y, 90, "#fff", op, 30);
    return k.sky([[0, "#a9c8d8"], [0.42, "#dfe6e2"], [0.7, "#fbe3cd"], [1, "#fff4e6"]]) + k.glow(w * 0.64, y, 420, "#fff3d6", 0.9) + k.hills(y, 60, 6, "#b9cbd0", 2.6) + mist(y + 30, 0.7) +
      mosque(w * (k.tall ? 0.5 : 0.3), y + 110, 0.95, "#8facb6", null) + k.hills(y + 100, 44, 9, "#93b0b6", 2) + mist(y + 150, 0.75) + tree(w * 0.8, y + 206, 1.1, "#6d929a", 6) + tree(w * 0.9, y + 212, 0.8, "#6d929a", 9) + k.hills(y + 200, 36, 15, "#6d929a", 1.7) + mist(y + 262, 0.45) + k.hills(y + 300, 24, 27, "#4b757f", 2.2);
  }],
  ["old-rooftops", "Old city rooftops", "dark", (k) => {
    const { w, h } = k;
    return k.sky([[0, "#0d1b3e"], [0.5, "#2f4a86"], [0.78, "#7c86b8"], [0.95, "#d8b3a8"]]) + k.stars(90, h * 0.4, 17) + k.moon(w * 0.2, h * 0.2, 38, 0.2) + city(k, h - 170, "#5d6a9e", "#ffdf9e", 13, { lo: 50, hi: 130, minarets: 0.2 }) + city(k, h - 80, "#33427a", "#ffd183", 29, { lo: 50, hi: 150, domes: 0.4 }) + city(k, h, "#141d45", "#ffc566", 77, { lo: 50, hi: 150, minarets: 0.05, domes: 0.35 });
  }],
  ["above-clouds", "Above the clouds", "light", (k) => {
    const { w, h, m } = k, y = h * (k.tall ? 0.8 : 0.76), r = rng(12); let a = "", b = "";
    for (let i = 0; i < (k.tall ? 7 : 11); i++) { const X = (i / (k.tall ? 6 : 10)) * w; a += k.cloud(X, y + 30 + r() * 30, 1 + r() * 0.5, "#e9d7ea", 1, 3 + i); b += k.cloud(X + 50, y + 120 + r() * 36, 1.25 + r() * 0.5, "#fff8f4", 1, 30 + i); }
    return k.sky([[0, "#5f9fd4"], [0.45, "#a9d0ea"], [0.8, "#fbd9d3"]]) + k.glow(w * 0.75, y - 60, 420, "#fff2d2", 0.9) + k.cloud(w * 0.14, h * 0.2, 0.7, "#fff", 0.55, 8) + k.cloud(w * 0.86, h * 0.13, 0.5, "#fff", 0.5, 4) +
      mosque(m, y + 90, k.tall ? 1.35 : 1.55, k.lin([[0, "#ffffff"], [1, "#c9b7dc"]]), null, { gold: "#d9a441" }) + `<rect y="${y + 60}" width="${w}" height="${h}" fill="#e9d7ea"/>` + a + `<rect y="${y + 140}" width="${w}" height="${h}" fill="#fff8f4"/>` + b;
  }],
  ["monsoon", "Monsoon rain", "dark", (k) => {
    const { w, h, m } = k, b = h - 90, r = rng(5); let rain = "", rings = "";
    for (let i = 0; i < 300; i++) { const l = 22 + r() * 46, x = r() * (w + 200), y = r() * h; rain += `<path d="M${f(x)} ${f(y)}l${f(-l * 0.16)} ${f(l)}" opacity="${f(0.12 + r() * 0.4)}"/>`; }
    for (let i = 0; i < 26; i++) { const t = r(); rings += `<ellipse cx="${f(r() * w)}" cy="${f(b + 14 + t * 70)}" rx="${f(10 + t * 26)}" ry="${f(2 + t * 5)}" opacity="${f(0.2 + r() * 0.4)}"/>`; }
    const mq = mosque(m, b, k.tall ? 1.2 : 1.35, "#15302f", "#ffc873", { gold: "#15302f" });
    return k.sky([[0, "#1f3337"], [0.5, "#47666a"], [0.85, "#8fa9a4"]]) + [[0.1, 0.06, 2], [0.42, 0.02, 2.5], [0.78, 0.07, 2.2], [0.98, 0.01, 1.9]].map(([x, y, s], i) => k.cloud(w * x, h * y + 60, s, "#22383c", 0.75, 5 + i)).join("") +
      city(k, b, "#6d8a88", null, 8, { lo: 30, hi: 90, minarets: 0 }) + k.glow(m, b - 40, 330, "#ffc873", 0.3) + mq + tree(w * 0.1, b, 1.5, "#15302f", 4) + tree(w * 0.92, b, 1.3, "#15302f", 7) + `<rect y="${b}" width="${w}" height="100" fill="${k.lin([[0, "#5f7d7b"], [1, "#1a3335"]])}"/>` + mirror(b, mq, 0.45, 0.32) + `<g fill="none" stroke="#d5e8e2" stroke-width="1.3">${rings}</g><g stroke="#dcecea" stroke-width="1.5" stroke-linecap="round">${rain}</g>`;
  }],
  ["bengal-river", "River boats", "warm", (k) => {
    const { w, h } = k, y = h * (k.tall ? 0.74 : 0.62), sx = w * 0.7;
    return k.sky([[0, "#f0a45e"], [0.35, "#f9c878"], [0.62, "#fee7b2"]]) + k.glow(sx, y - 96, 380, "#fffbe0", 0.9) + `<circle cx="${sx}" cy="${y - 100}" r="52" fill="#fffdf0"/>` + k.cloud(w * 0.2, h * 0.17, 0.8, "#fff1cf", 0.6, 3) + k.cloud(w * 0.48, h * 0.1, 0.55, "#fff1cf", 0.5, 6) +
      k.hills(y - 12, 14, 6, "#b98a4e", 3) + mosque(w * 0.2, y, 0.5, "#96683a", null) + [0.05, 0.09, 0.3, 0.34, 0.9, 0.95].map((x, i) => palm(w * x, y, 84 + (i % 3) * 18, i % 2 ? 12 : -12, "#96683a", 3 + i)).join("") +
      `<rect y="${y}" width="${w}" height="${h}" fill="${k.lin([[0, "#f7d48c"], [0.45, "#cf8d4c"], [1, "#7a4427"]])}"/>` + path(k, sx, y, "#fff7d6", 90) + water(k, y, "#fff0c0", 6, 80) + boat(w * 0.52, y + 40, 0.5, "#6a3b22", "#b84a2f") + boat(w * (k.tall ? 0.28 : 0.26), y + 128, k.tall ? 0.85 : 1.15, "#43210f", "#8f2f22") + boat(w * 0.86, y + (k.tall ? 220 : 170), k.tall ? 0.7 : 0.9, "#43210f", null);
  }],
  ["village-pond", "Village mosque", "light", (k) => {
    const { w, h } = k, y = h * (k.tall ? 0.78 : 0.7), x = w * (k.tall ? 0.5 : 0.62), g = "#2f7a4b", d = "#1f5a3a", s = k.tall ? 1.15 : 1.3;
    let msq = `<path d="${box(x - 170 * s, y - 100 * s, 340 * s, 101 * s)}${box(x - 184 * s, y - 110 * s, 368 * s, 13 * s)}" fill="#fffaf0"/><path d="${box(x - 170 * s, y - 14 * s, 340 * s, 15 * s)}" fill="#d9e2d4"/>`;
    for (const [dx, r] of [[-108, 40], [0, 54], [108, 40]]) msq += `<path d="${box(x + (dx - r * 0.86) * s, y - 122 * s, r * 1.72 * s, 14 * s)}" fill="#e9efe2"/><path d="${onion(x + dx * s, y - 121 * s, r * s)}" fill="${k.lin([[0, "#46a06a"], [1, "#25714a"]], 1, 0.3)}"/>${finial(x + dx * s, y - (121 + r * 1.68) * s, 0.7 * s, "#d5a437")}`;
    for (const dx of [-168, 168]) msq += `<path d="${box(x + (dx - 11) * s, y - 176 * s, 22 * s, 177 * s)}${box(x + (dx - 16) * s, y - 132 * s, 32 * s, 6 * s)}${box(x + (dx - 16) * s, y - 178 * s, 32 * s, 7 * s)}" fill="#f4f3e6"/><path d="${onion(x + dx * s, y - 178 * s, 14 * s)}" fill="#2c7c51"/>`;
    msq += `<path d="${[-108, 0, 108].map((dx) => arch(x + dx * s, y - 14 * s, (dx ? 42 : 52) * s, (dx ? 66 : 76) * s)).join("")}" fill="#2a6047"/>`;
    const trees = palm(w * 0.07, y, 300, 40, d, 3) + palm(w * 0.14, y, 230, -24, d, 6) + palm(w * 0.95, y, 280, -36, d, 9) + (k.tall ? "" : tree(w * 0.3, y, 1.35, g, 5) + tree(w * 0.37, y, 1, "#3c8c58", 8) + tree(w * 0.86, y, 1.15, g, 3));
    return k.sky([[0, "#8fd0e8"], [0.5, "#d9f0ee"], [0.75, "#fff2d6"]]) + k.cloud(w * 0.24, h * 0.17, 0.9, "#fff", 0.9, 3) + k.cloud(w * 0.78, h * 0.12, 0.65, "#fff", 0.85, 6) + k.hills(y - 34, 26, 11, "#a8d3ae", 3.4) + k.hills(y - 12, 16, 5, "#78b985", 4) + msq + trees +
      `<rect y="${y}" width="${w}" height="${h}" fill="${k.lin([[0, "#8fc9c0"], [1, "#2d7a78"]])}"/>` + mirror(y, msq + trees, 0.4, 0.62) + water(k, y, "#eafff6", 14, 50) + `<path d="M-5 ${y - 5}H${w + 5}V${y + 7}Q${w * 0.7} ${y + 14} ${w * 0.4} ${y + 8}T-5 ${y + 10}Z" fill="#3f8f57"/>`;
  }],
  ["mud-mosque", "Earth-built mosque", "warm", (k) => {
    const { w, h, m } = k, b = h - 60, s = k.tall ? 1.15 : 1.4; let wall = "", stick = "", hole = "";
    const tw = (dx, wd, ht) => { const X = m + dx * s, W = wd * s, H = ht * s; wall += `M${f(X - W * 0.62)} ${b + 5}C${f(X - W * 0.5)} ${f(b - H * 0.5)} ${f(X - W * 0.46)} ${f(b - H * 0.7)} ${f(X - W * 0.34)} ${f(b - H)}Q${f(X)} ${f(b - H - 60 * s)} ${f(X + W * 0.34)} ${f(b - H)}C${f(X + W * 0.46)} ${f(b - H * 0.7)} ${f(X + W * 0.5)} ${f(b - H * 0.5)} ${f(X + W * 0.62)} ${b + 5}Z` + box(X - 2 * s, b - H - 56 * s, 4 * s, 30 * s); for (let r = 0; r < Math.floor(ht / 48); r++) for (const q of [-0.3, 0, 0.3]) stick += box(X + q * W - 11 * s, b - (52 + r * 46) * s, 22 * s, 4 * s); };
    for (let i = 0; i < 12; i++) { const X = m + (-352 + i * 64) * s; wall += `M${f(X - 32 * s)} ${b + 5}V${f(b - 118 * s)}Q${f(X)} ${f(b - 176 * s)} ${f(X + 32 * s)} ${f(b - 118 * s)}V${b + 5}Z`; hole += arch(X, b, 22 * s, 62 * s); }
    tw(-170, 104, 230); tw(170, 104, 230); tw(0, 130, 292);
    return k.sky([[0, "#2f6f8f"], [0.45, "#8fb7b0"], [0.72, "#f3cf96"], [1, "#eda765"]]) + k.glow(w * 0.16, h * 0.62, 340, "#fff0bf", 0.8) + `<circle cx="${w * 0.16}" cy="${h * 0.62}" r="44" fill="#fff6d8"/>` + k.hills(b - 40, 20, 8, "#dda066", 2) + `<path d="${wall}" fill="${k.lin([[0, "#d08a4e"], [1, "#96552d"]])}" stroke="#8a4c27" stroke-width="1.5"/><path d="${stick}" fill="#5d3018"/><path d="${hole}" fill="#5a2d17"/>` + (k.tall ? "" : palm(w * 0.08, b + 8, 210, 26, "#6b3a1e", 4) + palm(w * 0.93, b + 8, 250, -30, "#6b3a1e", 7)) + k.hills(b + 4, 7, 9, "#b9723c", 2) + k.grain(0.16);
  }],
  ["spiral-minaret", "Spiral minaret", "warm", (k) => {
    const { w, h } = k, b = h * (k.tall ? 0.86 : 0.88), x = w * (k.tall ? 0.52 : 0.74), s = k.tall ? 1.3 : 1.35, L = [[150, 74], [122, 66], [96, 58], [71, 50], [48, 40]]; let y = b - 34 * s, o = `<path d="${box(x - 176 * s, y, 352 * s, 36 * s)}" fill="#a9683f"/>`;
    const body = k.lin([[0, "#edbb80"], [0.45, "#c98852"], [1, "#7c4229"]], 1, 0), under = "#6e3a25";
    L.forEach(([r, ht], i) => { const R = r * s, H = ht * s, T = y - H; o += `<path d="M${f(x - R)} ${f(y)}L${f(x - R * 0.9)} ${f(T)}H${f(x + R * 0.9)}L${f(x + R)} ${f(y)}Q${f(x)} ${f(y + R * 0.13)} ${f(x - R)} ${f(y)}Z" fill="${body}"/><path d="M${f(x - R)} ${f(y - H * 0.02)}Q${f(x + R * 0.1)} ${f(y - H * 0.1)} ${f(x + R * 0.94)} ${f(y - H * 0.72)}L${f(x + R * 0.92)} ${f(y - H * 0.9)}Q${f(x)} ${f(y - H * 0.28)} ${f(x - R * 0.99)} ${f(y - H * 0.16)}Z" fill="#f6d3a0" opacity=".85"/><path d="M${f(x - R)} ${f(y)}Q${f(x + R * 0.1)} ${f(y - H * 0.06)} ${f(x + R * 0.95)} ${f(y - H * 0.66)}" stroke="${under}" stroke-width="3" fill="none" opacity=".6"/>`; y = T; });
    o += `<path d="${box(x - 24 * s, y - 34 * s, 48 * s, 36 * s)}" fill="${body}"/><path d="${[-14, 0, 14].map((d) => arch(x + d * s, y, 9 * s, 22 * s)).join("")}" fill="${under}"/>`;
    return k.sky([[0, "#e6d3b4"], [0.5, "#f5dfb6"], [0.85, "#f3bd86"]]) + `<circle cx="${w * 0.2}" cy="${h * 0.36}" r="${k.tall ? 90 : 110}" fill="#fff3d3"/>` + k.hills(b - 24, 18, 3, "#dba574", 1.4) + `<path d="${Array.from({ length: Math.ceil(w / 70) + 1 }, (_, i) => box(i * 70 - 10, b - 58, 71, 60) + box(i * 70 + 14, b - 66, 20, 66)).join("")}" fill="#c58a5c"/>` + o + k.hills(b, 6, 9, "#a9683f", 1.3) + k.hills(b + 46, 14, 19, "#8a4f30", 1.1) + k.grain(0.13);
  }],
  ["garden-water", "Garden and water", "light", (k) => {
    const { w, h, m } = k, y = h * (k.tall ? 0.72 : 0.6), s = k.tall ? 0.95 : 1.05, wh = k.lin([[0, "#ffffff"], [1, "#e4d8d6"]]), B = w * 0.62;
    const p = mosque(m, y, s, wh, "#a995ab", { gold: "#c99a3a", rim: "#d3c4c4" });
    let tr = ""; for (let i = 0; i < 7; i++) { const t = (i / 6) ** 1.6, ht = 70 + t * 250, Y = y + 8 + t * (h - y) * 0.72; for (const d of [-1, 1]) tr = tr + cypress(m + d * (96 + t * w * 0.46), Y, ht, i % 2 ? "#2f6b4d" : "#26593f"); }
    return k.sky([[0, "#f7c6bf"], [0.4, "#fbe2d2"], [0.62, "#fff5e4"]]) + k.cloud(w * 0.2, h * 0.16, 0.7, "#fff", 0.6, 4) + k.cloud(w * 0.83, h * 0.22, 0.55, "#fff", 0.6, 7) + k.hills(y - 26, 22, 4, "#bcd3bd", 4) + p + `<rect y="${y}" width="${w}" height="${h}" fill="${k.lin([[0, "#a7cf9b"], [1, "#4f9364"]])}"/><path d="M${m - 52} ${y}H${m + 52}L${m + B * 0.62} ${h}H${m - B * 0.62}Z" fill="#f3e4d3"/><path d="M${m - 30} ${y}H${m + 30}L${m + B * 0.42} ${h}H${m - B * 0.42}Z" fill="${k.lin([[0, "#fbe6da"], [0.4, "#9fc9cd"], [1, "#4f98a5"]])}"/>` + `<g opacity=".4" clip-path="${k.def((i) => `<clipPath id="${i}"><path d="M${m - 30} ${y}H${m + 30}L${m + B * 0.42} ${h}H${m - B * 0.42}Z"/></clipPath>`)}">${mirror(y, p, 1, 0.7)}</g>` + tr;
  }],
  ["snow-night", "Winter night", "dark", (k) => {
    const { w, h, m } = k, b = h - 90, r = rng(19); let fl = "", firs = "";
    for (let i = 0; i < 190; i++) fl += `<circle cx="${f(r() * w)}" cy="${f(r() * h)}" r="${f(1 + r() ** 3 * 4)}" opacity="${f(0.35 + r() * 0.6)}"/>`;
    const fir = (x, a) => { for (let j = 0; j < 4; j++) { const Y = b + 16 - a + j * a * 0.2, W = a * (0.13 + j * 0.06); firs += `<path d="M${f(x)} ${f(Y)}L${f(x + W)} ${f(Y + a * 0.34)}H${f(x - W)}Z" fill="#274a6e"/><path d="M${f(x)} ${f(Y)}L${f(x + W * 0.62)} ${f(Y + a * 0.21)}Q${f(x + W * 0.2)} ${f(Y + a * 0.13)} ${f(x)} ${f(Y + a * 0.2)}Q${f(x - W * 0.3)} ${f(Y + a * 0.13)} ${f(x - W * 0.62)} ${f(Y + a * 0.21)}Z" fill="#eaf4ff"/>`; } };
    for (const [x, a] of k.tall ? [[0.05, 210], [0.96, 240]] : [[0.05, 230], [0.12, 170], [0.2, 210], [0.8, 190], [0.88, 250], [0.96, 180]]) fir(w * x, a);
    const S = k.tall ? 1.2 : 1.35, cap = [[0, 216, 78], [-118, 134, 40], [118, 134, 40]].map(([d, y, q]) => `M${f(m + (d - q) * S)} ${f(b - y * S + 12)}Q${f(m + d * S)} ${f(b - y * S - q * 0.62 * S)} ${f(m + (d + q) * S)} ${f(b - y * S + 12)}Q${f(m + (d + q * 0.4) * S)} ${f(b - y * S)} ${f(m + d * S)} ${f(b - y * S + 8)}T${f(m + (d - q) * S)} ${f(b - y * S + 12)}Z`).join("");
    return k.sky([[0, "#0e1f40"], [0.55, "#34598c"], [0.9, "#a9c4e0"]]) + k.moon(w * 0.82, h * 0.18, 44, 0.3, "#f4f8ff") + k.peaks(b - 20, 170, 6, "#6f92bb", 120) + k.glow(m, b - 40, 300, "#ffd48a", 0.35) + mosque(m, b, S, "#1a3558", "#ffd27c", { style: "ottoman", gold: "#dfeaf7" }) + `<path d="${cap}" fill="#f4f9ff"/>` + firs + k.hills(b + 6, 14, 5, "#dbe8f6", 1.6) + k.hills(b + 46, 14, 8, "#f7fbff", 1.2) + `<g fill="#fff">${fl}</g>`;
  }],
  ["arch-window", "Window to the night", "dark", (k) => {
    const { w, h, m } = k, W = k.tall ? w * 0.84 : 620, H = h * (k.tall ? 0.84 : 0.88), b = h - (k.tall ? 130 : 56), clip = k.def((i) => `<clipPath id="${i}"><path d="${arch(m, b, W, H)}"/></clipPath>`), tile = starGrid(k, 96, (t) => `<polygon points="${khatam(t / 2, t / 2, t / 2)}" fill="none" stroke="#c99b4d" stroke-width="1.4" opacity=".42"/><polygon points="${khatam(t / 2, t / 2, t * 0.2)}" fill="#c99b4d" opacity=".16"/>`);
    return k.fill(k.lin([[0, "#3a1d22"], [1, "#22101a"]])) + k.fill(tile) + `<path d="${arch(m, b + 14, W + 92, H + 74)}" fill="#2a131c"/><path d="${arch(m, b + 14, W + 92, H + 74)}" fill="none" stroke="#d9ab59" stroke-width="3"/><path d="${arch(m, b + 8, W + 44, H + 38)}" fill="none" stroke="#d9ab59" stroke-width="1.5" opacity=".7"/>` +
      `<g clip-path="${clip}">` + k.sky([[0, "#0b1537"], [0.55, "#2b4583"], [0.85, "#d09a86"]]) + k.stars(150, h * 0.7, 33) + k.moon(m + W * 0.2, b - H * 0.62, 42, 0.13) + city(k, b - 40, "#475a92", null, 9, { lo: 30, hi: 90 }) + mosque(m - W * 0.1, b, 0.9, "#111b42", "#ffcb74", { gold: "#111b42" }) + `</g><path d="${arch(m, b, W, H)}" fill="none" stroke="#f0c878" stroke-width="5"/><path d="${box(m - W / 2 - 66, b, W + 132, 20)}" fill="#e0b260"/><path d="${box(m - W / 2 - 80, b + 20, W + 160, 12)}" fill="#9a6d33"/>` + k.grain(0.14);
  }],
  ["arcade", "Mosque arcade", "warm", (k) => {
    const { w, h, m } = k, vy = h * 0.6, a0 = k.tall ? 92 : 104, h0 = k.tall ? 190 : 150, N = 7, C = ["#fbe6bd", "#f4d4a0", "#e9bf85", "#d9a56b", "#c28a55", "#a37045", "#7b5033"], G = (i) => 1.42 ** i; let o = "", tiles = "";
    for (let i = 0; i < N; i++) { // from the far end towards us
      const t = G(i), last = i === N - 1, fl = last ? h + 30 : vy + 34 * t, W = a0 * t, H = h0 * t + (last ? fl - vy - 34 * t : 0), a = arch(m, fl, W, H);
      o += `<path fill-rule="evenodd" d="${last ? `M-5 -5H${w + 5}V${h + 40}H-5Z` : box(m - W * 1.2, -5, W * 2.4, fl + 5)}${a}" fill="${C[i]}"/><path d="${a}" fill="none" stroke="#fff3d6" stroke-width="${f(1.2 + i * 0.8)}" opacity=".5"/>`;
      if (!last) tiles += `<path d="M-5 ${f(fl)}H${w + 5}" stroke="#8d5e39" stroke-width="${f(1 + i * 0.4)}" opacity=".35"/>`;
    }
    const floor = `<rect y="${vy + 30}" width="${w}" height="${h}" fill="${k.lin([[0, "#fff1d2"], [0.35, "#dcae77"], [1, "#8d5e39"]])}"/>${tiles}` + [-2.2, -1.3, -0.45, 0.45, 1.3, 2.2].map((d) => `<path d="M${f(m + d * 26)} ${vy + 34}L${f(m + d * 26 * G(6.6))} ${f(vy + 34 * G(6.6))}" stroke="#8d5e39" stroke-width="1.6" opacity=".3"/>`).join("");
    const shine = `<path d="M${m - 40} ${vy + 34}H${m + 40}L${m + 34 * G(6)} ${h}H${m - 34 * G(6)}Z" fill="${k.lin([[0, "#fffbef", 0.9], [1, "#ffe9bf", 0]])}"/>`;
    return k.fill("#fffaf0") + floor + shine + o + k.glow(m, vy - 40, 420, "#fff8e2", 0.75) + lantern(k, m, vy - (k.tall ? 420 : 330), k.tall ? 0.9 : 0.75, { metal: "#5f3c22" }) + k.grain(0.12);
  }],
  ["lattice-light", "Light through the lattice", "warm", (k) => {
    const { w, h } = k, hz = h * 0.76, sw = Math.round((k.tall ? w * 0.34 : w * 0.24) / 60) * 60;
    // whole stars and whole diamonds only, so the patches of light have clean edges
    const patch = (nx, ny, q, c) => { let s = ""; for (let i = 0; i < nx; i++) for (let j = 0; j < ny; j++) { s += `<polygon points="${khatam((i + 0.5) * q, (j + 0.5) * q, q * 0.41)}"/>`; if (i && j) s += `<path d="M${f(i * q)} ${f((j - 0.17) * q)}l${f(q * 0.17)} ${f(q * 0.17)}l${f(-q * 0.17)} ${f(q * 0.17)}l${f(-q * 0.17)} ${f(-q * 0.17)}z"/>`; } return `<g fill="${c}">${s}</g>`; };
    const q = k.tall ? 92 : 118, clip = k.def((i) => `<clipPath id="${i}"><rect x="${sw + 16}" width="${w}" height="${hz}"/></clipPath>`);
    return k.fill(k.lin([[0, "#7a4a2c"], [1, "#4d2a1b"]], 1, 0.4)) + `<rect width="${sw}" height="${hz}" fill="#2f170f"/><g transform="translate(0 ${f(hz % 60)})">${patch(sw / 60, Math.floor(hz / 60), 60, "#fff6d8")}</g><path d="${box(sw, 0, 16, hz)}" fill="#1f0e09"/><path d="${box(0, 0, sw, hz % 60)}" fill="#1f0e09"/>` + k.glow(sw * 0.4, h * 0.3, w * 0.5, "#ffe7b0", 0.4) +
      `<g clip-path="${clip}"><path d="M${sw + 16} -20L${w} ${h * 0.16}V${hz}L${sw + 16} ${h * 0.6}Z" fill="${k.lin([[0, "#ffe2a4", 0.3], [1, "#ffe2a4", 0.02]], 1, 0)}"/><g filter="${k.blur(1.8)}" opacity=".55" transform="translate(${f(sw + w * 0.14)} ${f(h * 0.1)}) skewY(14)">${patch(k.tall ? 4 : 6, k.tall ? 8 : 3, q, "#ffe2a4")}</g></g>` +
      `<rect y="${hz}" width="${w}" height="${h}" fill="${k.lin([[0, "#6b3e26"], [1, "#2f170f"]])}"/><path d="M0 ${hz}H${w}" stroke="#2f170f" stroke-width="3"/><g filter="${k.blur(2)}" opacity=".75" transform="translate(${f(sw * 0.5)} ${f(hz + 16)}) skewX(40) scale(1 ${k.tall ? 0.6 : 0.42})">${patch(k.tall ? 5 : 9, k.tall ? 7 : 4, q, "#ffe2a4")}</g>` + k.grain(0.16);
  }],
  ["lanterns", "Hanging lanterns", "dark", (k) => {
    const { w, h } = k, r = rng(8); let bo = "";
    for (let i = 0; i < 34; i++) { const x = r() * w, y = h * 0.35 + r() * h * 0.65, q = 8 + r() * 34; bo += k.soft(x, y, q, q, r() > 0.5 ? "#ffc66b" : "#5fd0bf", 0.05 + r() * 0.16, 5); };
    const L = k.tall ? [[0.16, 330, 1.05], [0.5, 90, 0.7], [0.84, 220, 1.2], [0.34, 70, 0.45]] : [[0.07, 210, 1.15], [0.17, 60, 0.75], [0.27, 150, 0.55], [0.76, 90, 0.6], [0.85, 230, 1.3], [0.95, 70, 0.85]];
    return k.fill(k.rad([[0, "#1c6a66"], [0.6, "#0d3f43"], [1, "#062227"]])) + bo + L.map(([x, y, s]) => lantern(k, w * x, y, s)).join("") + city(k, h, "#041a1e", null, 15, { lo: 20, hi: 80 }) + k.grain(0.12);
  }],
  ["stained-glass", "Coloured glass", "dark", (k) => {
    const { w, h, m } = k, n = k.tall ? 1 : 3, W = k.tall ? w * 0.74 : 330, H = k.tall ? h * 0.78 : h * 0.8, b = h * 0.92, col = ["#1c7fa0", "#d9443f", "#f0a92e", "#2a9d6a", "#5b49a8"]; let o = "", floor = "";
    for (let j = 0; j < n; j++) {
      const x = m + (j - (n - 1) / 2) * 480, t = W / 4, clip = k.def((i) => `<clipPath id="${i}"><path d="${arch(x, b, W, H)}"/></clipPath>`); let g = "";
      for (let a = -1; a < 6; a++) for (let c = -1; c < Math.ceil(H / t) + 1; c++) { const X = x - W / 2 + a * t, Y = b - (c + 1) * t, q = Math.abs(a * 2 + c * 3 + j) % 5; g += `<rect x="${f(X)}" y="${f(Y)}" width="${f(t)}" height="${f(t)}" fill="${col[(q + 2) % 5]}" opacity=".78"/><polygon points="${khatam(X + t / 2, Y + t / 2, t / 2)}" fill="${col[q]}"/><polygon points="${starPts(X + t / 2, Y + t / 2, t * 0.24, t * 0.11)}" fill="#ffe9b0"/>`; g += `<polygon points="${khatam(X + t / 2, Y + t / 2, t / 2)}" fill="none" stroke="#120d18" stroke-width="5"/><path d="M${f(X)} ${f(Y)}h${f(t)}v${f(t)}h${f(-t)}z" fill="none" stroke="#120d18" stroke-width="3"/>`; floor += c < 3 && a >= 0 && a < 4 ? k.soft(X + t / 2 + 70, b + 26 + c * 20, t * 0.6, 13, col[q], 0.3, 9) : ""; }
      o += k.glow(x, b - H * 0.55, W * 0.95, "#ffcf83", 0.35) + `<g clip-path="${clip}">${g}<rect x="${x - W / 2}" y="${b - H}" width="${W}" height="${H}" fill="${k.lin([[0, "#fff6d0", 0.42], [0.5, "#fff", 0.05], [1, "#120d18", 0.35]])}"/></g><path d="${arch(x, b, W, H)}" fill="none" stroke="#0c0811" stroke-width="14"/><path d="${arch(x, b + 4, W + 36, H + 28)}" fill="none" stroke="#5a4354" stroke-width="3"/>`;
    }
    return k.fill(k.lin([[0, "#2b1f33"], [1, "#19111f"]])) + o + `<rect y="${b}" width="${w}" height="${h}" fill="#130c18"/>${floor}` + k.grain(0.18);
  }],
  ["lamp-and-book", "Lamp and open book", "dark", (k) => {
    const { w, h } = k, b = h * (k.tall ? 0.84 : 0.8), x = w * (k.tall ? 0.36 : 0.27), s = k.tall ? 1.05 : 1.2, lx = x + 285 * s; let ln = "";
    for (let i = 0; i < 6; i++) ln += `<path d="M${f(-128 + i * 3)} ${-128 + i * 11}Q-70 ${-146 + i * 11} -16 ${-126 + i * 11}M16 ${-126 + i * 11}Q70 ${-146 + i * 11} ${f(128 - i * 3)} ${-128 + i * 11}"/>`;
    return k.fill(k.lin([[0, "#1b1410"], [0.8, "#3a2516"]])) + k.fill(starGrid(k, 130, (t) => `<polygon points="${khatam(t / 2, t / 2, t / 2)}" fill="none" stroke="#e0a85a" stroke-width="1.2" opacity=".1"/>`)) + k.glow(lx, b - 110 * s, 560, "#ffb859", 0.55) + `<rect y="${b}" width="${w}" height="${h}" fill="${k.lin([[0, "#6d4023"], [0.12, "#4e2b17"], [1, "#1f0f08"]])}"/>` + k.glow(lx, b + 10, 330, "#ffc777", 0.4) +
      `<ellipse cx="${x}" cy="${b + 12}" rx="${190 * s}" ry="13" fill="#140903" opacity=".55"/><g transform="translate(${x} ${b + 8}) scale(${s})"><path d="M-96 0L70 -112L92 -100L-66 0Z" fill="#8a5128"/><path d="M96 0L-70 -112L-92 -100L66 0Z" fill="#a9683a"/><path d="M-158 -146Q-80 -96 0 -84Q80 -96 158 -146L150 -156Q76 -108 0 -98Q-76 -108 -150 -156Z" fill="#1f5a45"/><path d="M0 -92Q-60 -146 -148 -156L-138 -64Q-56 -78 0 -66Z" transform="translate(0 -22)" fill="#fbf0d5"/><path d="M0 -92Q60 -146 148 -156L138 -64Q56 -78 0 -66Z" transform="translate(0 -22)" fill="#f3e3bd"/><path d="M0 -114V-88" stroke="#b9975e" stroke-width="3"/><g transform="translate(0 -20)" fill="none" stroke="#a08a62" stroke-width="2.4" opacity=".5">${ln}</g></g>` + `<ellipse cx="${lx}" cy="${b + 10}" rx="${58 * s}" ry="9" fill="#140903" opacity=".6"/>` + lantern(k, lx, b - 148 * s, s, { cord: false, metal: "#6b3f12" }) + k.grain(0.16);
  }],
  ["iftar-table", "Iftar table", "warm", (k) => {
    const { w, h } = k, b = h * (k.tall ? 0.82 : 0.76), x = w * (k.tall ? 0.42 : 0.66), s = k.tall ? 1 : 1.2, r = rng(6), wx = k.tall ? w * 0.5 : w * 0.7; let dates = "";
    for (let row = 0; row < 4; row++) for (let i = 0; i < 9 - row * 2; i++) { const X = (i - (8 - row * 2) / 2) * 25 + (r() - 0.5) * 6, Y = -72 - row * 15; dates += `<g transform="translate(${f(X)} ${f(Y)}) rotate(${f((r() - 0.5) * 60)})"><ellipse rx="17" ry="9.5" fill="${["#5b2413", "#73311a", "#47190c"][Math.floor(r() * 3)]}"/><path d="M-9 -4Q0 -7 9 -4" stroke="#c07a4c" stroke-width="1.8" fill="none" opacity=".7"/></g>`; }
    const glass = (X, S) => `<g transform="translate(${f(X)} ${b + 6}) scale(${S})"><path d="M-30 -112H30L23 0H-23Z" fill="#fff" opacity=".35"/><path d="M-28 -84H28L22.500 -4H-22.500Z" fill="#cfe9ea" opacity=".85"/><ellipse cy="-84" rx="28" ry="5" fill="#eefafa"/><path d="M-30 -112H30L23 0H-23Z" fill="none" stroke="#fff" stroke-width="2.4" opacity=".9"/><path d="M-20 -76L-15.500 -14" stroke="#fff" stroke-width="4" opacity=".7" stroke-linecap="round"/></g>`;
    return k.fill(k.lin([[0, "#f4d9b4"], [1, "#e6b98b"]])) + `<path d="${arch(wx, b, 420, k.tall ? 900 : 610)}" fill="${k.lin([[0, "#f58e5a"], [0.6, "#ffc98a"], [1, "#fff0c9"]])}"/><circle cx="${wx + 70}" cy="${b - 300}" r="50" fill="#fff8dd"/><path d="M${wx - 210} ${b}V${b - 120}Q${wx - 90} ${b - 170} ${wx + 40} ${b - 118}T${wx + 210} ${b - 140}V${b}Z" fill="#c4683f" opacity=".75"/>` + `<path d="${arch(wx, b, 420, k.tall ? 900 : 610)}" fill="none" stroke="#fff4de" stroke-width="16"/><path d="${arch(wx, b, 452, k.tall ? 930 : 640)}" fill="none" stroke="#c08a58" stroke-width="3"/>` +
      `<rect y="${b}" width="${w}" height="${h}" fill="${k.lin([[0, "#a5532f"], [1, "#6e2f1c"]])}"/><rect y="${b}" width="${w}" height="10" fill="#c97546"/>` + `<ellipse cx="${x}" cy="${b + 34}" rx="${200 * s}" ry="16" fill="#4c1d10" opacity=".45"/><g transform="translate(${x} ${b + 34}) scale(${s})">${dates}<path d="M-136 -74H136C130 -26 84 -4 44 0H-44C-84 -4 -130 -26 -136 -74Z" fill="#1c7f82"/><path d="M-136 -74H136L134 -60H-134Z" fill="#f6ead0"/>${Array.from({ length: 11 }, (_, i) => `<polygon points="${khatam(-110 + i * 22, -40, 9)}" fill="#f3c566"/>`).join("")}</g>` + glass(x + 215 * s, s * 1.1) + (k.tall ? "" : glass(x + 300 * s, s * 0.95)) + k.grain(0.12);
  }],
  ["zellige", "Mosaic corner", "light", (k) => {
    const { w, h } = k, mk = (cx, cy, R) => { const col = ["#1a86a0", "#dfa233", "#259a7c", "#c04a34", "#f7efe0"]; let o = ""; for (let ring = 7; ring >= 1; ring--) { const n = 16, r = (R * ring) / 7, q = (R * (ring - 1)) / 7; for (let i = 0; i < n; i++) { const a = (6.283 * i) / n + (ring % 2 ? 0 : 6.283 / n / 2), d = 6.283 / n / 2; const P = (rr, aa) => `${f(cx + rr * Math.cos(aa))},${f(cy + rr * Math.sin(aa))}`; o += `<polygon points="${P(r, a)} ${P((r + q) / 2, a + d * 0.86)} ${P(q, a)} ${P((r + q) / 2, a - d * 0.86)}" fill="${col[ring % 4]}" stroke="#f7efe0" stroke-width="1.5"/><polygon points="${P(r * 0.985, a + d)} ${P((r + q) / 2 + R * 0.028, a + d * 1.62)} ${P(r * 0.9, a + d)} ${P((r + q) / 2 + R * 0.028, a + d * 0.38)}" fill="${col[(ring + 2) % 4]}" stroke="#f7efe0" stroke-width="1.5"/>`; } } return o + `<polygon points="${starPts(cx, cy, R / 7, R / 11, 16)}" fill="#d99a2b"/>`; };
    const R = k.tall ? w * 0.72 : h * 0.72;
    return k.fill("#f7efe0") + k.fill(starGrid(k, 110, (t) => `<polygon points="${khatam(t / 2, t / 2, t / 2)}" fill="none" stroke="#cbb68f" stroke-width="1.2" opacity=".35"/>`)) + `<circle cx="${w}" cy="${h}" r="${R + 34}" fill="#f7efe0"/><circle cx="${w}" cy="${h}" r="${R}" fill="#12304c"/><circle cx="${w}" cy="${h}" r="${R + 18}" fill="none" stroke="#17395c" stroke-width="9"/><circle cx="${w}" cy="${h}" r="${R + 30}" fill="none" stroke="#d99a2b" stroke-width="3"/>` + mk(w, h, R) + `<circle r="${R * 0.5 + 26}" fill="#f7efe0"/><circle r="${R * 0.5}" fill="#12304c"/><circle r="${R * 0.5 + 16}" fill="none" stroke="#17395c" stroke-width="7"/>` + mk(0, 0, R * 0.5) + k.grain(0.1, 0.6);
  }],
  ["gold-lines", "Gold on emerald", "dark", (k) => {
    const { w, h } = k, t = k.tall ? 225 : 200, fade = k.def((i) => `<mask id="${i}"><rect width="${w}" height="${h}" fill="${k.rad([[0, "#000"], [0.45, "#222"], [1, "#fff"]])}"/></mask>`), gold = k.lin([[0, "#f6dd98"], [0.5, "#b98a35"], [1, "#f0cf80"]], 1, 1);
    let g = ""; for (let x = 0; x < w; x += t) for (let y = 0; y < h; y += t) { const X = x + t / 2, Y = y + t / 2; g += `<polygon points="${khatam(X, Y, t / 2)}"/><polygon points="${khatam(X, Y, t * 0.41)}" stroke-width="1"/><polygon points="${starPts(X, Y, t * 0.3, t * 0.125)}"/><circle cx="${X}" cy="${Y}" r="${t * 0.07}" stroke-width="1"/><path d="M${x} ${y}m0 ${-t * 0.1}l${t * 0.1} ${t * 0.1}l${-t * 0.1} ${t * 0.1}l${-t * 0.1} ${-t * 0.1}z" stroke-width="1"/>`; }
    return k.fill(k.rad([[0, "#12664b"], [0.7, "#0a4433"], [1, "#052a20"]])) + `<g fill="none" stroke="${gold}" stroke-width="2.2" mask="${fade}">${g}</g>` + k.grain(0.2);
  }],
  ["illuminated-page", "Illuminated page", "light", (k) => {
    const { w, h } = k, flower = (x, y, s, rot) => `<g transform="translate(${f(x)} ${f(y)}) rotate(${rot}) scale(${s})"><path d="M0 0C60 10 120 60 130 130M0 0C10 60 60 120 130 130M22 8C70 -8 120 6 170 40M8 22C-8 70 6 120 40 170" fill="none" stroke="#b98a35" stroke-width="3"/>${[[130, 130, 30], [172, 42, 17], [42, 172, 17], [84, 22, 12], [22, 84, 12], [70, 70, 18]].map(([a, b, r], i) => `<g transform="translate(${a} ${b})">${Array.from({ length: 8 }, (_, j) => `<ellipse cy="${-r * 0.62}" rx="${r * 0.3}" ry="${r * 0.5}" transform="rotate(${j * 45})" fill="${["#1d4e89", "#a6362e", "#a6362e", "#2a7a5b", "#2a7a5b", "#1d4e89"][i]}"/>`).join("")}<circle r="${r * 0.3}" fill="#e2b04a"/></g>`).join("")}${[[52, 14, 20], [14, 52, 70], [112, 74, 60], [74, 112, 30], [146, 20, 10], [20, 146, 80]].map(([a, b, d]) => `<path transform="translate(${a} ${b}) rotate(${d})" d="M0 0Q12 -12 28 0Q12 9 0 0Z" fill="#2a7a5b"/>`).join("")}</g>`;
    const W = Math.floor((w - 70) / 36) * 36, H = Math.floor((h - 70) / 36) * 36, px = (w - W) / 2, py = (h - H) / 2, s = k.tall ? 0.95 : 1.05, z = 52;
    const band = k.def((i) => `<pattern id="${i}" width="36" height="36" patternUnits="userSpaceOnUse" x="${px}" y="${py}"><rect width="36" height="36" fill="#1d4e89"/><polygon points="${khatam(18, 18, 16)}" fill="#e2b04a"/><polygon points="${starPts(18, 18, 8, 4)}" fill="#a6362e"/></pattern>`);
    return k.fill(k.rad([[0, "#fdf6e3"], [1, "#ecdcb6"]])) + `<path fill-rule="evenodd" d="${box(px, py, W, H)}${box(px + 36, py + 36, W - 72, H - 72)}" fill="${band}"/><path d="${box(px - 7, py - 7, W + 14, H + 14)}${box(px + 43, py + 43, W - 86, H - 86)}" fill="none" stroke="#b98a35" stroke-width="3"/>` + flower(px + z, py + z, s, 0) + flower(px + W - z, py + z, s, 90) + flower(px + W - z, py + H - z, s, 180) + flower(px + z, py + H - z, s, 270) + k.grain(0.13, 0.6);
  }],
  ["white-relief", "White carved arches", "light", (k) => {
    const { w, h } = k, W = k.tall ? w / 2 : w / 5, n = k.tall ? 2 : 5; let o = "";
    // a soft shadow from faint outlines, each wider than the last: a real blur here took over a second
    const sh = (d) => { let s = ""; for (let v = 32; v > 0; v -= 4) s += `<path d="${d}" transform="translate(0 10)" fill="none" stroke="#9a8f80" stroke-linejoin="round" stroke-width="${f(v * 2)}" stroke-opacity="${(0.42 * 0.114 * Math.exp(-v * v / 392)).toFixed(4)}"/>`; return s; };
    for (let i = 0; i < n; i++) { const x = (i + 0.5) * W; o += [[0.9, 0.9, "#f7f3ec"], [0.76, 0.84, "#f1ece3"], [0.62, 0.78, "#faf8f3"]].map(([a, b, c]) => { const d = arch(x, h + 20, W * a, h * b); return sh(d) + `<path d="${d}" fill="${c}"/>`; }).join("") + `<g fill="none" stroke="#d8cdbb" stroke-width="1.6" opacity=".9"><polygon points="${khatam(x, h * 0.44, W * 0.13)}"/><polygon points="${starPts(x, h * 0.44, W * 0.085, W * 0.04)}"/></g>`; }
    return k.fill(k.lin([[0, "#fffdf9"], [1, "#e9e2d6"]])) + k.fill(starGrid(k, 90, (t) => `<polygon points="${khatam(t / 2, t / 2, t / 2)}" fill="none" stroke="#dcd2c1" stroke-width="1.2" opacity=".7"/>`)) + o + k.grain(0.08);
  }],
  ["eid-sky", "Eid evening", "dark", (k) => {
    const { w, h } = k, r = rng(14), gold = "#f5cf7c"; let o = "";
    const n = k.tall ? 7 : 13; for (let i = 0; i < n; i++) { const x = ((i + 0.5) / n) * w, y = (k.tall ? 90 : 60) + Math.abs(i / (n - 1) - 0.5) * (k.tall ? 420 : 380) * (0.6 + r() * 0.6), R = 12 + r() * 14; o += `<path d="M${f(x)} -5V${f(y - R)}" stroke="${gold}" stroke-width="1.2" opacity=".6"/>` + (i % 3 === 1 ? `<path transform="translate(${f(x)} ${f(y + R * 0.23)}) rotate(30) scale(${f(R / 9)})" d="M-5.600 -9.600A11 11 0 1 0 9.600 5.600A9.400 9.400 0 1 1 -5.600 -9.600Z" fill="${gold}"/>` : `<polygon points="${starPts(x, y, R, R * 0.42, 5)}" fill="${gold}"/>`); }
    const sag = (y, d, s) => { let q = `<path d="M-10 ${y}Q${w / 2} ${y + d} ${w + 10} ${y}" stroke="#e8c78a" stroke-width="2" fill="none"/>`; const c = ["#e4572e", "#f3a712", "#2a9d8f", "#f6e7cb"], N = Math.round(w / 62); for (let i = 1; i < N; i++) { const t = i / N, X = -10 + t * (w + 20), Y = y + 2 * d * t * (1 - t); q += `<path d="M${f(X - 19)} ${f(Y)}H${f(X + 19)}L${f(X)} ${f(Y + 40)}Z" fill="${c[(i + s) % 4]}"/>`; } return q; };
    return k.sky([[0, "#1b1042"], [0.5, "#4b2170"], [0.8, "#a83e76"], [1, "#f08a6b"]]) + k.stars(120, h * 0.7, 9) + o + k.glow(w / 2, h, w * 0.45, "#ffb879", 0.5) + city(k, h - 30, "#7a2f6b", "#ffd892", 11, { lo: 40, hi: 120, minarets: 0.2 }) + sag(h - (k.tall ? 420 : 300), 90, 0) + mosque(w / 2, h - 14, k.tall ? 1.2 : 1.25, "#241046", "#ffcf7a", { gold: "#f5cf7c" }) + k.hills(h - 24, 6, 3, "#241046");
  }],
].map(([id, name, tone, draw]) => ({ id, name, tone, draw }));

/** Draws a scene: its SVG text and how much paper grain it wants. */
export function render(id, w = 1600, h = 900) {
  const s = SCENES.find((x) => x.id === id), k = kit(id, w, h), body = s.draw(k);
  return { svg: wrap(k, body, s.name), noise: k.noise || 0 };
}
