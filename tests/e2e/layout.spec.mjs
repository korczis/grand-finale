// One container, and width belongs to the layout (rule project.one-container), measured on the
// built pages: a container never stands in another, all of a page share their edges, and a block in
// the normal flow fills its parent. One page of every folder in both languages, on a desktop and on
// a phone. The exceptions are the named ones of registry/containers.toml.
import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { BASE, ROOT, expect, sitemapUrls, test } from './fixtures.mjs';

const folder = (url) => url.replace(BASE, '').replace(/[^/]+\/$/, '');
const all = sitemapUrls();
const urls = all.filter((u, i) => all.findIndex((v) => folder(v) === folder(u)) === i);
const named = parse(fs.readFileSync(path.join(ROOT, 'registry/containers.toml'), 'utf8')).exception
  .filter((e) => /^\.|-/.test(e.what)).map((e) => (e.what.startsWith('.') ? e.what : `.${e.what.replace(/[^\w-]/g, '\\$&')}`)).join();

/** What breaks the one container on the open page. */
const uneven = (skip) => {
  const say = (e) => `${location.pathname} ${e.tagName.toLowerCase()}${e.id ? `#${e.id}` : ''} "${e.textContent.trim().replace(/\s+/g, ' ').slice(0, 40)}"`;
  const box = (e) => {
    const r = e.getBoundingClientRect();
    const s = getComputedStyle(e);
    const px = (k) => parseFloat(s[k]) || 0;
    return { left: r.left + px('borderLeftWidth') + px('paddingLeft'), right: r.right - px('borderRightWidth') - px('paddingRight') };
  };
  const shown = (e) => e.checkVisibility() && e.getBoundingClientRect().width > 0;
  const containers = [...document.querySelectorAll('.gf-container')].filter(shown);
  const edges = new Set(containers.map((e) => { const r = e.getBoundingClientRect(); return `${Math.round(r.left)}-${Math.round(r.right)}`; }));
  const found = containers.filter((e) => e.parentElement.closest('.gf-container')).map((e) => `${say(e)}: a container in a container`);
  if (!containers.length || edges.size > 1) found.push(`${location.pathname}: the containers end at ${edges.size} different edges: ${[...edges].join(', ')}`);
  for (const e of document.querySelectorAll('main :is(p, h1, h2, h3, h4, ul, ol, dl, dd, blockquote, pre, figure, header, nav, section, article, aside, div)')) {
    const s = getComputedStyle(e);
    if (!['block', 'grid', 'flex'].includes(s.display) || ['absolute', 'fixed'].includes(s.position) || s.float !== 'none') continue;
    // In a grid or a flex row the columns decide; in the flow a block fills its parent.
    if (getComputedStyle(e.parentElement).display !== 'block' || e.closest(skip) || e.closest('dialog, svg, [data-graph]') || !shown(e)) continue;
    const p = box(e.parentElement);
    const r = e.getBoundingClientRect();
    if (p.right - r.right - (parseFloat(s.marginRight) || 0) > 1.5) found.push(`${say(e)}: ends ${Math.round(p.right - r.right)} px before its column`);
  }
  return found;
};

/** Sections too close to what stands above them, and panels in panels, on the open page. */
const apart = () => {
  const boxes = [...document.querySelectorAll('main :is(.gf-panel, .gf-card) :is(.gf-panel, .gf-card)')];
  // A menu that floats over a box is not in it.
  const found = boxes.filter((e) => !['absolute', 'fixed'].includes(getComputedStyle(e).position) && !e.matches('[id^="dd-"]')).map((e) => `${location.pathname} #${e.id}: a box in a box`);
  for (const e of document.querySelectorAll('main .format > :first-child')) {
    if (e.checkVisibility() && parseFloat(getComputedStyle(e).marginTop) > 0) found.push(`${location.pathname} #${e.id}: a text that starts with a space of its own`);
  }
  for (const h of document.querySelectorAll('main .gf-h2')) {
    if (!h.checkVisibility()) continue;
    // What the reader sees above the heading may stand beside its section, its column or its grid.
    let part = h;
    let above;
    while (part.tagName !== 'MAIN' && !above) {
      const top = part.getBoundingClientRect().top;
      for (let e = part.previousElementSibling; e && !above; e = e.previousElementSibling) {
        const box = e.getBoundingClientRect();
        if (e.checkVisibility() && box.height > 0 && box.bottom <= top + 1 && !['absolute', 'fixed'].includes(getComputedStyle(e).position)) above = e;
      }
      if (!above) part = part.parentElement;
    }
    // One line right above a heading, its kind or its status, belongs to it.
    if (!above || (part === h && above.getBoundingClientRect().height < 32)) continue;
    const box = h.closest('.gf-panel, .gf-card');
    const apartFrom = box && !box.contains(above) ? box : h;
    const gap = apartFrom.getBoundingClientRect().top - above.getBoundingClientRect().bottom;
    if (gap < (apartFrom === h ? 24 : 12)) found.push(`${location.pathname} #${h.id}: ${Math.round(gap)} px under the block above it`);
  }
  return found;
};

for (const [name, width, height] of [['desktop', 1920, 1000], ['phone', 390, 844]]) {
  for (const lang of ['cs', 'en']) {
    test(`every page has one container and its blocks fill their columns (${name}, ${lang})`, async ({ page }) => {
      test.setTimeout(120000);
      await page.setViewportSize({ width, height });
      const found = [];
      for (const url of urls.filter((u) => u.startsWith(`${BASE}en/`) === (lang === 'en'))) {
        await page.goto(url);
        found.push(...await page.evaluate(uneven, named));
      }
      expect(found).toEqual([]);
    });
  }
}

test('two sections stand the same distance apart on every page, and no box stands in a box of the same kind', async ({ page }) => {
  test.setTimeout(120000);
  await page.setViewportSize({ width: 1920, height: 1000 });
  const found = [];
  for (const url of urls.filter((u) => !u.startsWith(`${BASE}en/`))) {
    await page.goto(url);
    found.push(...await page.evaluate(apart));
  }
  expect(found).toEqual([]);
});

test('a narrowed block, a container in a container, two edges, a heading too close and a box in a box are found', async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1000 });
  await page.goto(BASE);
  await page.setContent(`<main><div class="gf-container" style="width:900px"><p style="max-width:300px">narrow</p><p>wide</p>
    <div style="display:grid;grid-template-columns:1fr 1fr"><p>a column</p><p>another</p></div><div class="gf-container" style="width:400px">inner</div></div></main>`);
  const found = (await page.evaluate(uneven, named)).join('\n');
  expect(found).toContain('"narrow": ends 600 px before its column');
  expect(found).toContain('a container in a container');
  expect(found).toContain('2 different edges');
  expect(found).not.toContain('"wide"');
  expect(found).not.toContain('"a column"');
  await page.setContent(`<main><section>above</section><section><h2 class="gf-h2" id="close">close</h2></section>
    <section style="margin-top:48px"><h2 class="gf-h2" id="far">far</h2><div class="gf-panel"><div class="gf-card" id="inner">x</div></div></section>
    <p>kind</p><h2 class="gf-h2" id="kicked">kicked</h2>
    <div class="gf-panel">panel</div><div style="display:grid"><div><section><h2 class="gf-h2" id="deep">deep</h2></section></div></div>
    <div class="gf-panel" style="margin-top:14px"><h2 class="gf-h2" id="boxed" style="margin-top:0">boxed</h2></div><article class="format"><h2 id="first" style="margin-top:38px">first</h2><h2 id="second" style="margin-top:38px">second</h2></article></main>`);
  const near = (await page.evaluate(apart)).join('\n');
  expect(near).toMatch(/#close: \d+ px under the block above it/);
  expect(near).toMatch(/#deep: \d+ px under the block above it/);
  expect(near).toContain('#inner: a box in a box');
  expect(near).toContain('#first: a text that starts with a space of its own');
  expect(near).not.toMatch(/#(?:far|second|kicked|boxed)/);
});
