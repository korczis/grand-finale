// The look of the drawing, held (I0070): what every kind of step, its outcomes and connections are
// painted with, on a phone and a desktop, in the light and the dark theme. It is compared with
// graph-look.json rather than with a picture: pictures differ with the fonts of the computer that
// takes them, and this names the part that changed. After a wanted change:
//   GF_LOOK_UPDATE=1 npx playwright test -c tests/e2e/playwright.config.mjs e2e/graph-look.spec --workers=1
// writes the record and a picture of each drawing to test-results, to be looked at before a commit.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { BASE, expect, test } from './fixtures.mjs';

const FILE = new URL('./graph-look.json', import.meta.url);
const UPDATE = process.env.GF_LOOK_UPDATE === '1';
const held = () => (existsSync(FILE) ? JSON.parse(readFileSync(FILE, 'utf8')) : {});
// Between them these pages draw every kind that has a colour of its own.
const PAGES = { plan: 'en/how-it-works/', threats: 'en/architecture/threat-model/', servers: 'en/architecture/distributed-coordination/', engine: 'en/architecture/rust-rhai-wasm/' };
const SCREENS = { phone: { width: 390, height: 844 }, desktop: { width: 1440, height: 900 } };

/** The drawing in words, and what on it is too weak to be read. */
const look = (el) => {
  const { cy, dir } = el.__gf;
  // The kinds' own look, without a chosen step and the steps of a run, which are painted over it;
  // in one go with the reading, so nothing on the page paints in between.
  const passed = cy.nodes('.port.dim').toArray().map((p) => [p.data('text'), p.style('color'), Number(p.style('opacity'))]);
  el.__gf.select(null, false);
  cy.elements().removeClass('now on dim far aim warn bad');
  const cx = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const rgb = (colour) => {
    cx.clearRect(0, 0, 1, 1);
    cx.fillStyle = colour;
    cx.fillRect(0, 0, 1, 1);
    return [...cx.getImageData(0, 0, 1, 1).data].slice(0, 3);
  };
  const light = (c) => {
    const [r, g, b] = c.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const over = (c, ground, opacity) => c.map((v, i) => v * opacity + ground[i] * (1 - opacity));
  const ratio = (a, b) => (Math.max(light(a), light(b)) + 0.05) / (Math.min(light(a), light(b)) + 0.05);
  const ground = rgb(getComputedStyle(el).backgroundColor);
  const weak = [];
  const need = (what, colour, behind, least, opacity = 1) => {
    const r = ratio(over(rgb(colour), behind, opacity), behind);
    if (r < least) weak.push(`${what}: ${r.toFixed(2)} of ${least}`);
  };
  // What did not happen in a run is paler, and its words are still there to be read.
  for (const [text, colour, opacity] of passed) if (text) need('the words of an outcome a run did not take', colour, ground, 4.5, opacity);
  const out = { dir, ground, kinds: {}, outcomes: {}, connections: {} };
  for (const n of cy.nodes('.node').toArray()) {
    const kind = n.classes().find((c) => c.startsWith('kind-')).slice(5);
    const accent = n.style('background-gradient-stop-colors').match(/rgb\([^)]+\)|#\w+/g)[0];
    const card = rgb(n.style('background-color'));
    out.kinds[kind + (n.hasClass('simulated') ? ', simulated' : '')] = {
      shape: n.style('shape'), card, ink: rgb(n.style('color')), accent: rgb(accent),
      border: [n.style('border-style'), n.style('border-width'), ...rgb(n.style('border-color'))],
    };
    need(`the words of ${kind}`, n.style('color'), card, 4.5);
    need(`the stripe of ${kind}`, accent, card, 3);
    if (n.hasClass('simulated')) need('the dashes of a simulated effect', n.style('border-color'), ground, 3);
  }
  for (const p of cy.nodes('.port').toArray()) {
    const id = p.hasClass('open') ? 'open' : 'wired';
    out.outcomes[id] = { shape: p.style('shape'), dot: rgb(p.style('background-color')), ink: rgb(p.style('color')), opacity: p.style('opacity') };
    if (p.data('text')) need(`the words of an outcome (${id})`, p.style('color'), ground, 4.5, Number(p.style('opacity')));
  }
  for (const e of cy.edges().toArray()) {
    const id = e.hasClass('fallback') ? 'fallback' : 'usual';
    out.connections[id] = { line: e.style('line-style'), width: e.style('width'), colour: rgb(e.style('line-color')), arrow: e.style('target-arrow-shape'), opacity: e.style('opacity') };
    need(`a connection (${id})`, e.style('line-color'), ground, 3, Number(e.style('opacity')));
  }
  return { out, weak: [...new Set(weak)], passed: passed.length };
};

for (const [name, url] of Object.entries(PAGES)) {
  for (const [screen, viewport] of Object.entries(SCREENS)) {
    for (const theme of ['light', 'dark']) {
      const key = `${name}, ${screen}, ${theme}`;
      test(`the drawing looks as recorded and can be read: ${key}`, async ({ page }, info) => {
        await page.setViewportSize(viewport);
        await page.addInitScript((t) => localStorage.setItem('color-theme', t), theme);
        await page.goto(BASE + url);
        const fig = page.locator('[data-graph]').first();
        await fig.scrollIntoViewIfNeeded();
        await expect(fig).toHaveAttribute('data-dir', /RIGHT|DOWN/, { timeout: 15000 });
        const canvas = fig.locator('[data-graph-canvas]');
        // The page with a player paints its first run on the drawing a moment after it is there.
        if (name === 'plan') await expect.poll(() => canvas.evaluate((el) => el.__gf.cy.$('.now').length && el.__gf.cy.$('.dim').length)).toBeGreaterThan(0);
        const { out, weak, passed } = await canvas.evaluate(look);
        expect(passed > 0, 'a run leaves something out only on the page with a player').toBe(name === 'plan');
        if (UPDATE) {
          await canvas.screenshot({ path: info.outputPath(`${name}-${screen}-${theme}.png`) });
          writeFileSync(FILE, `${JSON.stringify({ ...held(), [key]: out }, null, 1).replace(/\[\s+([^\][{}]*?)\s+\]/g, (_, x) => `[${x.replace(/\s+/g, ' ')}]`)}\n`);
        }
        expect(out).toEqual(held()[key]);
        expect(weak).toEqual([]);
      });
    }
  }
}

test('every kind the component has a colour for is on a recorded drawing', async ({ page }) => {
  await page.goto(`${BASE}en/how-it-works/`);
  const src = await page.evaluate(async () => (await fetch(document.querySelector('script[src*="gf-graph.js"]').src)).text());
  const kinds = [...src.split('const KIND_ACCENT = {')[1].split('};')[0].matchAll(/(\w+): '--/g)].map((m) => m[1]);
  const drawn = new Set(Object.values(held()).flatMap((d) => Object.keys(d.kinds).map((k) => k.split(',')[0])));
  expect(kinds.length).toBeGreaterThan(10);
  expect(kinds.filter((k) => !drawn.has(k))).toEqual([]);
});
