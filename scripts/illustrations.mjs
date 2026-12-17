#!/usr/bin/env node
// Illustrations of Grand Finale, generated as deterministic SVG (seeded, no clock): the README
// banner, the hero background, the four cycle slides of the landing carousel and an animated
// macOS-style terminal playing scripts/terminal-session.json, light and dark.
//
//   node scripts/illustrations.mjs           write site/static/img/*.svg
//   node scripts/illustrations.mjs --check   write nothing; exit 1 when a file would change
//
// The motif is the protocol itself: a heartbeat of confirmations that falls silent, friends who
// attest, a quorum that agrees, coordinators who acknowledge, and a hold before the release.

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const OUT = path.join(ROOT, 'site/static/img');

// mulberry32: a small seeded PRNG, so every run draws the same picture.
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const THEMES = {
  dark: { bg0: '#0b1020', bg1: '#111a33', ink: '#e6ecff', sub: '#9fb0d9', grid: '#1e2a4d', brand: '#5b8cff', warn: '#fbbf24', danger: '#f87171', ok: '#34d399' },
  light: { bg0: '#f5f8ff', bg1: '#e6eeff', ink: '#0b1020', sub: '#3c4a6b', grid: '#d3ddf5', brand: '#1d4ed8', warn: '#b45309', danger: '#b91c1c', ok: '#047857' },
};

const f = (n) => Number(n.toFixed(1));
// Greedy word wrap: SVG text does not wrap, and foreignObject does not render everywhere.
function wrap(text, width) {
  const lines = [''];
  for (const word of text.split(' ')) {
    const cur = lines[lines.length - 1];
    if (cur && (cur + ' ' + word).length > width) lines.push(word);
    else lines[lines.length - 1] = cur ? `${cur} ${word}` : word;
  }
  return lines;
}
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');

function defs(t, id) {
  return `<defs>
  <linearGradient id="${id}-bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${t.bg0}"/><stop offset="1" stop-color="${t.bg1}"/></linearGradient>
  <radialGradient id="${id}-glow" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="${t.brand}" stop-opacity="0.45"/><stop offset="1" stop-color="${t.brand}" stop-opacity="0"/></radialGradient>
  <linearGradient id="${id}-fade" x1="0" x2="1"><stop offset="0" stop-color="${t.brand}"/><stop offset="0.62" stop-color="${t.brand}"/><stop offset="0.8" stop-color="${t.warn}"/><stop offset="1" stop-color="${t.danger}"/></linearGradient>
</defs>`;
}

// A starfield of evidence: points that thin out from left (confirmations) to right (silence).
function field(r, t, w, h, n) {
  let s = '';
  for (let i = 0; i < n; i++) {
    const x = r() * w;
    const y = r() * h;
    const keep = r() > (x / w) * 0.75;
    if (!keep) continue;
    s += `<circle cx="${f(x)}" cy="${f(y)}" r="${f(0.6 + r() * 1.4)}" fill="${t.sub}" opacity="${f(0.15 + r() * 0.35)}"/>`;
  }
  return s;
}

// The heartbeat: regular pulses (confirmations) that fall silent, then a flat line to the end.
function heartbeat(r, w, y0, pulses, silenceAt) {
  let d = `M0 ${y0}`;
  const step = (w * silenceAt) / pulses;
  for (let i = 0; i < pulses; i++) {
    const x = i * step;
    const amp = 38 * (1 - i / (pulses * 1.6)) * (0.85 + r() * 0.3);
    d += ` L${f(x + step * 0.35)} ${y0} L${f(x + step * 0.45)} ${f(y0 - amp)} L${f(x + step * 0.55)} ${f(y0 + amp * 0.45)} L${f(x + step * 0.65)} ${y0}`;
  }
  return `${d} L${w} ${y0}`;
}

// A quorum: k friend nodes in an arc, linked to one centre.
function quorum(t, cx, cy, rad, k, met) {
  let s = '';
  for (let i = 0; i < k; i++) {
    const a = Math.PI * (1.1 + (0.8 * i) / (k - 1));
    const x = cx + Math.cos(a) * rad;
    const y = cy + Math.sin(a) * rad;
    const on = i < met;
    s += `<line x1="${f(cx)}" y1="${f(cy)}" x2="${f(x)}" y2="${f(y)}" stroke="${on ? t.warn : t.grid}" stroke-width="2"/>`;
    s += `<circle cx="${f(x)}" cy="${f(y)}" r="9" fill="${on ? t.warn : t.bg1}" stroke="${on ? t.warn : t.sub}" stroke-width="2"/>`;
  }
  return `${s}<circle cx="${f(cx)}" cy="${f(cy)}" r="13" fill="${t.danger}"/>`;
}

function banner(theme) {
  const t = THEMES[theme];
  const r = rng(20261217);
  const w = 1280;
  const h = 320;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="Grand Finale: a heartbeat of confirmations falls silent, friends attest, a quorum agrees.">
${defs(t, 'b')}
<rect width="${w}" height="${h}" fill="url(#b-bg)"/>
${field(r, t, w, h, 260)}
<circle cx="1080" cy="150" r="170" fill="url(#b-glow)"/>
<path d="${heartbeat(r, w, 230, 9, 0.62)}" fill="none" stroke="url(#b-fade)" stroke-width="3" stroke-linejoin="round"/>
${quorum(t, 1080, 205, 95, 5, 3)}
<text x="64" y="112" font-family="Inter, ui-sans-serif, system-ui, sans-serif" font-size="64" font-weight="800" fill="${t.ink}">Grand Finale</text>
<text x="66" y="156" font-family="Inter, ui-sans-serif, system-ui, sans-serif" font-size="22" fill="${t.sub}">Your decisions. Even when you can't make them.</text>
<text x="66" y="188" font-family="ui-monospace, SFMono-Regular, Menlo, monospace" font-size="15" fill="${t.brand}">plan → evidence → quorum → coordination → hold → release</text>
</svg>
`;
}

function background(theme) {
  const t = THEMES[theme];
  const r = rng(1217);
  const w = 1600;
  const h = 900;
  let lines = '';
  for (let i = 0; i < 7; i++) {
    lines += `<path d="${heartbeat(r, w, 120 + i * 120, 12, 0.5 + r() * 0.4)}" fill="none" stroke="${t.brand}" stroke-opacity="${f(0.05 + i * 0.012)}" stroke-width="2"/>`;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
${defs(t, 'g')}
<rect width="${w}" height="${h}" fill="url(#g-bg)"/>
${field(r, t, w, h, 520)}
${lines}
<circle cx="1300" cy="220" r="360" fill="url(#g-glow)"/>
</svg>
`;
}

const SLIDES = [
  { id: 'confirm', title: 'Confirm', text: 'Each cycle issues a fresh challenge; a signed reply inside the window keeps the plan idle.', draw: 'pulse' },
  { id: 'escalate', title: 'Escalate', text: 'Silence counts only on healthy channels. Then friends are asked to attest, with their own keys.', draw: 'friends' },
  { id: 'agree', title: 'Agree', text: 'k distinct no_contact attestations meet the quorum; coordinators acknowledge, bound to the plan digest.', draw: 'quorum' },
  { id: 'release', title: 'Release', text: 'A hold, then the simulated release. A signed stand-down before the hold ends always wins.', draw: 'hold' },
];

function slide(s, i, theme) {
  const t = THEMES[theme];
  const r = rng(100 + i);
  const w = 960;
  const h = 400;
  let art = '';
  if (s.draw === 'pulse') art = `<path d="${heartbeat(r, 420, 200, 4, 1)}" transform="translate(480 0)" fill="none" stroke="${t.ok}" stroke-width="4"/>`;
  if (s.draw === 'friends') {
    art = `<path d="${heartbeat(r, 420, 200, 2, 0.4)}" transform="translate(480 0)" fill="none" stroke="${t.warn}" stroke-width="4"/>`;
    for (let k = 0; k < 4; k++) art += `<circle cx="${700 + k * 55}" cy="${120 + (k % 2) * 40}" r="14" fill="none" stroke="${t.sub}" stroke-width="3" stroke-dasharray="4 4"/>`;
  }
  if (s.draw === 'quorum') art = quorum(t, 700, 250, 140, 5, 3);
  if (s.draw === 'hold') {
    art = `<rect x="560" y="150" width="280" height="22" rx="11" fill="${t.grid}"/><rect x="560" y="150" width="196" height="22" rx="11" fill="${t.danger}"/>`;
    art += `<text x="560" y="214" font-family="ui-monospace, monospace" font-size="18" fill="${t.sub}">hold 70% · stand-down still wins</text>`;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="${esc(`${i + 1}. ${s.title}: ${s.text}`)}">
${defs(t, `s${i}`)}
<rect width="${w}" height="${h}" fill="url(#s${i}-bg)"/>
${field(r, t, w, h, 120)}
<text x="56" y="92" font-family="ui-monospace, monospace" font-size="20" fill="${t.brand}">${String(i + 1).padStart(2, '0')} / 04</text>
<text x="56" y="150" font-family="Inter, ui-sans-serif, system-ui, sans-serif" font-size="52" font-weight="800" fill="${t.ink}">${esc(s.title)}</text>
${wrap(s.text, 36).map((l, k) => `<text x="56" y="${206 + k * 30}" font-family="Inter, ui-sans-serif, system-ui, sans-serif" font-size="21" fill="${t.sub}">${esc(l)}</text>`).join('')}
${art}
</svg>
`;
}


// The animated terminal: a macOS window whose lines type themselves in sequence and loop. Pure
// SVG + CSS keyframes, so GitHub animates it inside an <img>; reduced motion shows the end state.
const SESSION = JSON.parse(fs.readFileSync(path.join(ROOT, 'scripts/terminal-session.json'), 'utf8'));

function terminal(theme) {
  const t = THEMES[theme];
  const term = theme === 'dark'
    ? { win: '#0d1117', bar: '#161b22', text: '#e6edf3', dim: '#8b949e', prompt: '#3fb950', flag: '#79c0ff', ok: '#3fb950', edge: '#30363d' }
    : { win: '#ffffff', bar: '#f0f3f9', text: '#1f2328', dim: '#57606a', prompt: '#1a7f37', flag: '#0550ae', ok: '#1a7f37', edge: '#d0d7de' };
  const w = 960;
  const lineH = 30;
  const top = 64;
  const h = top + SESSION.lines.length * lineH + 36;
  const charMs = 28;
  const pause = 450;
  let at = 600;
  const timings = SESSION.lines.map((l) => {
    const start = at;
    const dur = l.kind === 'cmd' ? Math.max(300, l.text.length * charMs) : 120;
    at = start + dur + (l.kind === 'cmd' ? pause : 160);
    return { start, dur };
  });
  const total = at + 3500;
  const pct = (ms) => f((ms / total) * 100);
  let css = '';
  let body = '';
  SESSION.lines.forEach((l, i) => {
    const { start, dur } = timings[i];
    const y = top + i * lineH;
    const x0 = 28;
    const width = (l.kind === 'cmd' ? l.text.length + 2 : l.text.length) * 9.6 + 10;
    css += `@keyframes l${i}{0%,${pct(start)}%{clip-path:inset(0 100% 0 0)}${pct(start + dur)}%,97%{clip-path:inset(0 0 0 0)}100%{clip-path:inset(0 100% 0 0)}}`;
    css += `.l${i}{animation:l${i} ${total}ms ${l.kind === 'cmd' ? `steps(${l.text.length})` : 'linear'} infinite}`;
    const color = l.kind === 'ok' ? term.ok : l.kind === 'out' ? term.dim : term.text;
    let spans;
    if (l.kind === 'cmd') {
      const words = l.text.split(' ').map((wd) => {
        const c = wd.startsWith('-') ? term.flag : wd === '&&' ? term.dim : term.text;
        return `<tspan fill="${c}">${esc(wd)}</tspan>`;
      });
      spans = `<tspan fill="${term.prompt}">❯ </tspan>${words.join(' ')}`;
    } else {
      spans = `<tspan fill="${color}">${l.kind === 'ok' ? '✓ ' : ''}${esc(l.text)}</tspan>`;
    }
    body += `<g class="l${i}"><text x="${x0}" y="${y}" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace" font-size="16" xml:space="preserve">${spans}</text></g>`;
    void width;
  });
  const cursorY = top + (SESSION.lines.length - 1) * lineH + lineH - 16;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="A terminal session: ${esc(SESSION.lines.filter((l) => l.kind === 'cmd').map((l) => l.text).join('; '))}">
<style>${css}.cur{animation:blink 1s steps(1) infinite}@keyframes blink{50%{opacity:0}}@media (prefers-reduced-motion: reduce){g,.cur{animation:none!important;clip-path:none!important}}</style>
<rect x="0.5" y="0.5" width="${w - 1}" height="${h - 1}" rx="12" fill="${term.win}" stroke="${term.edge}"/>
<path d="M12 0.5h${w - 24}a11.5 11.5 0 0 1 11.5 11.5v24H0.5V12A11.5 11.5 0 0 1 12 0.5Z" fill="${term.bar}"/>
<line x1="0.5" y1="36" x2="${w - 0.5}" y2="36" stroke="${term.edge}"/>
<circle cx="22" cy="18" r="6" fill="#ff5f57"/><circle cx="42" cy="18" r="6" fill="#febc2e"/><circle cx="62" cy="18" r="6" fill="#28c840"/>
<text x="${w / 2}" y="23" text-anchor="middle" font-family="Inter, ui-sans-serif, system-ui, sans-serif" font-size="13" fill="${term.dim}">${esc(SESSION.title)}</text>
${body}
<rect class="cur" x="28" y="${cursorY}" width="9" height="18" fill="${term.text}" opacity="0.8"/>
</svg>
`;
  void t;
}

function files() {
  const out = new Map();
  for (const theme of Object.keys(THEMES)) {
    out.set(`banner-${theme}.svg`, banner(theme));
    out.set(`background-${theme}.svg`, background(theme));
    SLIDES.forEach((s, i) => out.set(`cycle-${i + 1}-${s.id}-${theme}.svg`, slide(s, i, theme)));
    out.set(`terminal-${theme}.svg`, terminal(theme));
  }
  return out;
}

const check = process.argv.includes('--check');
const stale = [];
fs.mkdirSync(OUT, { recursive: true });
for (const [name, svg] of files()) {
  const file = path.join(OUT, name);
  const cur = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : null;
  if (cur === svg) continue;
  if (check) stale.push(name);
  else fs.writeFileSync(file, svg);
}
if (stale.length) {
  console.error(`illustrations: stale (run node scripts/illustrations.mjs): ${stale.join(', ')}`);
  process.exit(1);
}
console.log(`illustrations: ${files().size} SVG ${check ? 'current' : 'written'} in site/static/img`);
export { SLIDES };
