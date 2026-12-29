// Four places, each in seven kinds of light (Fajr to late night).
import { f, rng, kit, box, onion, half, arch, finial, mosque, city, palm, tree, wrap } from "./kit.js";
import { water, path, mirror, boat } from "./scenes.js";
// sky, body [kind,x,y(0=top,1=horizon),r], sun colour, stars, far, mid, near, wall, roof, lit, water, glint, text
const T = {
  fajr:    { sky: [[0,"#13224c"],[.4,"#3f5688"],[.75,"#b98f97"],[1,"#f6c39a"]], body:["moon",.55,.24,30], stars:70, far:"#7d7fa3", mid:"#4c557f", near:"#1f2a50", wall:"#2b355f", roof:"#1f2a50", lit:"#ffd590", wat:["#c99c9c","#4a5a87","#1a264d"], glint:"#ffe2c4", ink:"#f7f0e2", acc:"#ffd08a" },
  sunrise: { sky: [[0,"#7fb2de"],[.4,"#c9d3dc"],[.72,"#ffc995"],[1,"#ffe9b8"]], body:["sun",.545,.8,56], sun:"#fffdf0", stars:0, far:"#b9a4b8", mid:"#8d7f98", near:"#54506a", wall:"#fff0dc", stone:["#fff1dd","#c08d84"], town:["#cdb3b6","#e3b9a0","#a87478"], roof:"#a4596a", lit:null, wat:["#ffd9a6","#c79aa0","#6b6b94"], glint:"#fff6d8", v:"#fff0da", ink:"#33202a", acc:"#8a4a1c" },
  dhuhr:   { sky: [[0,"#79bfe6"],[.55,"#bfe3f1"],[1,"#eef8ee"]], body:["sun",.56,.12,46], sun:"#fffef4", stars:0, clouds:1, far:"#a9cfd2", mid:"#79b58d", near:"#2c6f4e", wall:"#fffaf0", stone:["#ffffff","#b9ccd4"], town:["#b9d3da","#f0dfc4","#d8b48c"], roof:"#2f8a66", lit:null, wat:["#a9dbdd","#58aeb4","#22747f"], glint:"#f4ffff", v:"#eef9fa", ink:"#10303a", acc:"#0e5b57" },
  asr:     { sky: [[0,"#6fa9bf"],[.45,"#bcd0b8"],[1,"#ffd98c"]], body:["sun",.545,.42,48], sun:"#fffbe2", stars:0, clouds:.7, far:"#b3b08a", mid:"#83915a", near:"#46592f", wall:"#fff0cf", stone:["#fff4d8","#c98f4e"], town:["#c9bd97","#eac98e","#bd8449"], roof:"#a8602f", lit:null, wat:["#f3dca4","#b3a672","#5b6a50"], glint:"#fff5cf", v:"#fdf0cd", ink:"#33270f", acc:"#7a4e12" },
  maghrib: { sky: [[0,"#4a2352"],[.4,"#a33f5c"],[.74,"#ea7a52"],[1,"#ffc277"]], body:["sun",.545,.86,60], sun:"#fff0c4", stars:0, far:"#a04e60", mid:"#6d2f50", near:"#331530", wall:"#4a2040", roof:"#331530", lit:"#ffd28a", wat:["#f7a566","#a34a5b","#3f1d42"], glint:"#ffe6b0", ink:"#fff1de", acc:"#ffd08a" },
  isha:    { sky: [[0,"#0d1a42"],[.5,"#2f4488"],[.85,"#7a75b4"],[1,"#b48fb0"]], body:["moon",.55,.2,46], stars:150, far:"#4a5593", mid:"#2b3870", near:"#111b40", wall:"#1c2850", roof:"#111b40", lit:"#ffcf7a", wat:["#5b67a4","#233268","#0b1330"], glint:"#dfe6ff", ink:"#f3efe2", acc:"#f0c26a" },
  night:   { sky: [[0,"#050a1c"],[.6,"#101c42"],[1,"#2a3b70"]], body:["moon",.2,.16,46], stars:300, milky:1, far:"#2c3a6c", mid:"#1b2652", near:"#0a1230", wall:"#111a3a", roof:"#0a1130", lit:"#f2b560", wat:["#2b3a6c","#111c42","#060b1e"], glint:"#b9c6f0", ink:"#ece8dc", acc:"#e9c46a" },
};
export const TIMES = Object.keys(T);
function air(k, t, y) {
  const { w } = k, [kind, bx, by, r] = t.body, X = w * bx, Y = y * by; let s = k.fill(k.def((i) => `<linearGradient id="${i}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="${y}">${t.sky.map(([o, c]) => `<stop offset="${o}" stop-color="${c}"/>`).join("")}</linearGradient>`));
  if (t.stars) s += k.stars(t.stars, y * .92, 21);
  if (t.milky) { const q = rng(31); let b = ""; for (let i = 0; i < 260; i++) { const a = q(), o = (q() + q() + q() - 1.5) * 130; b += `<circle cx="${f(w * a + o * .5)}" cy="${f(y * (1 - a * 1.05) + o)}" r="${f(.5 + q() ** 4 * 1.5)}" opacity="${f(.25 + q() * .5)}"/>`; } s += `<g fill="#dfe4ff">${b}</g>`; }
  if (kind === "moon") s += k.moon(X, Y, r, .22, "#fdf0cc", -18);
  else s += k.glow(X, Y, 430, t.sun, .8) + `<circle cx="${f(X)}" cy="${f(Y)}" r="${r}" fill="${t.sun}"/>`;
  // the soft panel behind the text: [place across the panel, colour, strength]
  t.veil = t.lit ? (t.id === "maghrib" ? [[0, "#30101f", 0], [.36, "#30101f", .8], [1, "#260c1a", .84]] : t.id === "fajr" ? [[0, "#1c1c36", 0], [.36, "#1c1c36", .74], [1, "#17172e", .8]] : [[0, t.near, 0], [.35, t.near, .5], [1, t.near, .6]]) : [[0, t.v, 0], [.1, t.v, .2], [.3, t.v, .76], [1, t.v, .84]];
  if (t.clouds) s += k.cloud(w * .16, y * .24, .8, "#fff", .75 * t.clouds, 3) + k.cloud(w * .4, y * .13, .5, "#fff", .6 * t.clouds, 6);
  return { s, X };
}
const shade = (k, a, b) => k.lin([[0, a], [1, b]]);
const PLACES = {
  "lake-mosque": ["Mosque on the lake", (k, t) => {
    const { w, h } = k, y = h * .74, { s, X } = air(k, t, y), c = t.lit ? t.near : shade(k, ...t.stone), mq = mosque(w * .3, y + 1, 1.2, c, t.lit || t.near, { style: "ottoman", gold: t.lit || "#c08a35", rim: t.lit ? null : t.far });
    return s + k.peaks(y + 6, 110, 8, shade(k, t.far, t.mid), 100) + k.hills(y - 8, 18, 5, t.mid, 3) + mq + `<rect y="${y}" width="${w}" height="${h}" fill="${k.lin([[0, t.wat[0]], [.4, t.wat[1]], [1, t.wat[2]]])}"/>` + mirror(y, mq, .4, .7) + path(k, X, y, t.glint, 70) + water(k, y, t.glint) + boat(w * .56, y + 74, .62, t.near, null);
  }],
  "river-village": ["River village", (k, t) => {
    const { w, h } = k, y = h * .72, { s, X } = air(k, t, y), x = w * .3, z = 1.12, W = t.lit ? t.wall : t.wall, dk = t.near;
    let m = `<path d="${box(x - 170 * z, y - 100 * z, 340 * z, 101 * z)}${box(x - 184 * z, y - 110 * z, 368 * z, 13 * z)}" fill="${W}"/>`;
    for (const [dx, r] of [[-108, 40], [0, 54], [108, 40]]) m += `<path d="${box(x + (dx - r * .86) * z, y - 122 * z, r * 1.72 * z, 14 * z)}" fill="${W}"/><path d="${onion(x + dx * z, y - 121 * z, r * z)}" fill="${t.roof}"/>${finial(x + dx * z, y - (121 + r * 1.68) * z, .7 * z, t.lit || "#c89632")}`;
    for (const dx of [-168, 168]) m += `<path d="${box(x + (dx - 11) * z, y - 176 * z, 22 * z, 177 * z)}${box(x + (dx - 16) * z, y - 132 * z, 32 * z, 6 * z)}${box(x + (dx - 16) * z, y - 178 * z, 32 * z, 7 * z)}" fill="${W}"/><path d="${onion(x + dx * z, y - 178 * z, 14 * z)}" fill="${t.roof}"/>`;
    m += `<path d="${[-108, 0, 108].map((dx) => arch(x + dx * z, y - 8 * z, (dx ? 42 : 52) * z, (dx ? 66 : 76) * z)).join("")}" fill="${t.lit || dk}"/>`;
    const tr = palm(w * .05, y, 300, 40, dk, 3) + palm(w * .115, y, 220, -22, dk, 6) + tree(w * .47, y, 1.2, dk, 5) + tree(w * .53, y, .85, t.mid, 8) + palm(w * .6, y, 250, -30, dk, 9);
    return s + k.hills(y - 34, 26, 11, t.far, 3.4) + k.hills(y - 12, 16, 5, t.mid, 4) + m + tr + `<rect y="${y}" width="${w}" height="${h}" fill="${k.lin([[0, t.wat[0]], [.4, t.wat[1]], [1, t.wat[2]]])}"/>` + mirror(y, m + tr, .34, .62) + path(k, X, y, t.glint, 70) + water(k, y, t.glint, 14, 50) + boat(w * .5, y + 96, .95, t.lit ? "#0d0f1f" : "#4a2a1a", t.lit ? t.mid : "#b8452e");
  }],
  "desert-oasis": ["Desert oasis", (k, t) => {
    const { w, h } = k, y = h * .7, { s } = air(k, t, y), L = { fajr:["#a98f9c","#5a5a80","#3b4068","#252c52"], sunrise:["#f8d3a0","#dba274","#c18660","#95604a"], dhuhr:["#f7e0ae","#e6bd80","#d3a267","#b98350"], asr:["#f5cf8c","#d9a45c","#bd8544","#946030"], maghrib:["#e58a5c","#a04a50","#7c3348","#4a1f3a"], isha:["#6f7fb0","#36457f","#27346a","#141d45"], night:["#46548a","#1f2b58","#172148","#0a1130"] }[t.id];
    const trees = [[.36, 190, 26, 3], [.4, 250, -22, 5], [.445, 170, 26, 8], [.49, 215, 30, 11]].map(([x, a, b, q]) => palm(w * x, y + 62, a, b, t.near, q)).join("");
    return s + mosque(w * .13, y + 26, .5, t.lit ? t.near : shade(k, ...t.stone), t.lit || L[3], { gold: t.lit || "#c08a35" }) + k.hills(y + 20, 20, 6, t.lit ? L[1] : L[1], 2) + k.dune(w * .78, y + 6, w * .95, 120, shade(k, L[0], L[1]), shade(k, L[2], L[3])) + trees + `<ellipse cx="${w * .43}" cy="${y + 78}" rx="230" ry="17" fill="${k.lin([[0, t.wat[0]], [1, t.wat[1]]])}"/><ellipse cx="${w * .43}" cy="${y + 62}" rx="250" ry="7" fill="${t.near}" opacity=".5"/>` + k.dune(w * .1, y + 96, w * .9, 130, shade(k, L[0], L[1]), shade(k, L[2], L[3])) + k.dune(w * .55, y + 158, w * 1.4, 140, shade(k, L[0], L[2]), shade(k, L[2], L[3]), .6);
  }],
  "old-city": ["Old city", (k, t) => {
    const { w, h } = k, y = h * .82, { s } = air(k, t, y), lit = t.lit, dim = { night: .45 }[t.id] ?? 1;
    const c1 = lit ? t.far : t.town[0], c2 = lit ? t.mid : t.town[1], c3 = lit ? t.near : t.town[2];
    const g = (v) => `<g opacity="${dim}">${v}</g>`;
    return s + city(k, h - 175, c1, lit && dim === 1 ? "#ffe0a0" : null, 13, { lo: 50, hi: 120, minarets: .18 }) + mosque(w * .31, h - 110, 1.05, lit ? t.mid : shade(k, ...t.stone), lit || t.near, { gold: lit || "#c08a35" }) + city(k, h - 60, c2, lit || t.near, 29, { lo: 40, hi: 110, domes: .4 }) + city(k, h + 10, c3, lit || t.near, 77, { lo: 40, hi: 110, minarets: .04, domes: .35 });
  }],
};
/** Every place with its seven skies. */
export const LIVE = Object.entries(PLACES).map(([id, [name, draw]]) => ({
  id, name,
  times: TIMES.map((tid) => { const t = { ...T[tid], id: tid }, k = kit(`${id}--${tid}`, 1600, 900), body = draw(k, t); return { time: tid, svg: wrap(k, body, name), ink: t.ink, veil: t.veil }; }),
}));
