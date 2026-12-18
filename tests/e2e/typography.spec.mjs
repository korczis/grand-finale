// The type scale is derived and held (rule project.typography-is-derived, M007): typography.js
// over registry/typography.json gives every size (scripts/typography.mjs), and every route of
// the sitemap is walked at phone and desktop width: a text size outside that scale is refused.
import fs from 'node:fs';
import path from 'node:path';
import { CONFIG, load, render, scale } from '../../scripts/typography.mjs';
import { BASE, PUBLIC, ROOT, expect, test } from './fixtures.mjs';

const config = load(fs.readFileSync(path.join(ROOT, CONFIG), 'utf8'));
const s = scale(config);
const px = (rem) => Math.round(parseFloat(rem) * 16 * 100) / 100;
const SIZES = Object.values(s.steps).map((v) => px(v.fontSize));
const routes = [...fs.readFileSync(path.join(PUBLIC, 'sitemap.xml'), 'utf8').matchAll(/<loc>([^<]+)<\/loc>/g)]
  .map((m) => new URL(new URL(m[1]).pathname.replace(/^\/grand-finale\//, ''), BASE).href);

// Every text-bearing element inside main whose own text is not empty: its size must be a step
// of the scale. Code (its own monospace scale, 0.875em of its parent) and SVG text are not prose.
const offScale = (sizes) => [...document.querySelectorAll('main *')]
  .filter((el) => [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()))
  .filter((el) => !el.closest('code, pre, kbd, svg, .sr-only, [aria-hidden=true]') && el.getClientRects().length)
  .map((el) => [el.tagName.toLowerCase(), Math.round(parseFloat(getComputedStyle(el).fontSize) * 100) / 100, el.textContent.trim().slice(0, 40)])
  .filter(([, size]) => !sizes.some((x) => Math.abs(x - size) < 0.05));

test('the generated CSS is current and the config refuses what it cannot derive', () => {
  expect(fs.readFileSync(path.join(ROOT, 'site/styles/typography.gen.css'), 'utf8')).toBe(render(s));
  const bad = (patch) => () => load(JSON.stringify({ ...config, ...patch }));
  expect(bad({ extra: 1 })).toThrow(/unknown key 'extra'/);
  expect(bad({ scaleRatio: undefined })).toThrow(/'scaleRatio' is missing/);
  expect(bad({ steps: { sm: -1, lg: 1 } })).toThrow(/no 'base'/);
  expect(bad({ steps: { base: 0, sm: -1 } })).toThrow(/must grow/);
  expect(bad({ prose: { h1: 'huge' } })).toThrow(/prose.h1 names no step 'huge'/);
});

test('a size typed outside the scale is refused (negative control)', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  await page.evaluate(() => {
    const p = document.createElement('p');
    p.textContent = 'typed';
    p.style.fontSize = '13px';
    document.querySelector('main').append(p);
  });
  expect(await page.evaluate(offScale, SIZES)).toEqual([['p', 13, 'typed']]);
});

for (const [name, width] of [['phone', 390], ['desktop', 1280]]) {
  test(`${name}: every route sets its text on the typography.js scale`, async ({ page }) => {
    test.setTimeout(240_000);
    await page.setViewportSize({ width, height: 900 });
    const found = [];
    for (const url of routes) {
      await page.goto(url);
      for (const f of await page.evaluate(offScale, SIZES)) found.push(`${url.slice(BASE.length) || '/'} ${f.join(' ')}`);
    }
    expect(routes.length).toBeGreaterThan(200);
    expect(found).toEqual([]);
  });
}
