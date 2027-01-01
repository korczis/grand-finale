// The type scale is derived and held (rule project.typography-is-derived): typography.js over
// registry/typography.json gives every size (scripts/typography.mjs), and every page of the
// sitemap is read at phone and desktop width: a text size outside that scale is refused.
import fs from 'node:fs';
import path from 'node:path';
import { CONFIG, load, render, scale, typed, typedSources } from '../../scripts/typography.mjs';
import { BASE, ROOT, expect, siteText, test } from './fixtures.mjs';

const config = load(fs.readFileSync(path.join(ROOT, CONFIG), 'utf8'));
const s = scale(config);
const SIZES = Object.values(s.steps).map((v) => parseFloat(v.fontSize) * 16);
const PAGES = [...siteText('sitemap.xml').matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
// A few pages per test: a slow runner must not decide whether the walk ends in time.
const PER_TEST = 8;

// Every element of main that holds words of its own: its size must be a step of the scale. Code
// is sized from the text around it, and the text of an SVG or a canvas belongs to its drawing.
const offScale = (sizes) => [...document.querySelectorAll('main *')]
  .filter((el) => [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()))
  .filter((el) => !el.closest('code, pre, kbd, svg, .sr-only, [aria-hidden=true]') && el.getClientRects().length)
  .map((el) => [el.tagName.toLowerCase(), parseFloat(getComputedStyle(el).fontSize), el.textContent.trim().slice(0, 40)])
  .filter(([, size]) => !sizes.some((x) => Math.abs(x - size) < 0.05));

test('the generated scale is current and a config it cannot derive is refused', () => {
  expect(fs.readFileSync(path.join(ROOT, 'site/styles/typography.gen.css'), 'utf8')).toBe(render(s));
  const bad = (patch) => () => load(JSON.stringify({ ...config, ...patch }));
  expect(bad({ extra: 1 })).toThrow(/unknown key 'extra'/);
  expect(bad({ scaleRatio: undefined })).toThrow(/'scaleRatio' is missing/);
  expect(bad({ steps: { sm: -1, lg: 1 } })).toThrow(/no 'base'/);
  expect(bad({ steps: { base: 0, sm: -1 } })).toThrow(/must grow/);
  expect(bad({ print: { sm: '9px' } })).toThrow(/print.sm is no size in points/);
  expect(bad({ prose: { h1: 'huge' } })).toThrow(/prose.h1 names no step 'huge'/);
});

test('no source types a size beside the scale', () => {
  expect(typedSources()).toEqual([]);
  const css = ['.a { font-size: 13px; }', '.b { font-size: var(--text-lg); }', '/* font-size: 1px; */', '.c { font-size: clamp(1rem, 2vw, 2rem) }'];
  expect(typed('a.css', css.join('\n'))).toEqual(['a.css:1: font-size: 13px', 'a.css:4: font-size: clamp(1rem, 2vw, 2rem)']);
  expect(typed('b.html', '<p class="text-[13px] text-[#fff]" style="font-size: 2em">')).toEqual(['b.html:1: font-size: 2em', 'b.html:1: text-[13px]']);
  expect(typed('c.js', "{ 'font-size': 10.5 }")).toEqual([]);
});

test('a size set in the page itself is found (negative control)', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  await page.evaluate(() => {
    const p = document.createElement('p');
    p.textContent = 'typed';
    p.style.fontSize = '13px';
    document.querySelector('main').append(p);
  });
  expect(await page.evaluate(offScale, SIZES)).toEqual([['p', 13, 'typed']]);
});

for (let i = 0; i < PAGES.length; i += PER_TEST) {
  const part = PAGES.slice(i, i + PER_TEST);
  test(`every text size is a step of the scale: ${part[0].slice(BASE.length) || 'home'} and ${part.length - 1} more`, async ({ page }) => {
    test.slow(); // walks many pages
    const found = [];
    for (const url of part) {
      await page.goto(url);
      for (const [name, width] of [['phone', 390], ['desktop', 1280]]) {
        await page.setViewportSize({ width, height: 900 });
        for (const f of await page.evaluate(offScale, SIZES)) found.push(`${url} ${name}: ${f.join(' ')}`);
      }
    }
    expect(found).toEqual([]);
  });
}
