// Every page the sitemap lists shares well on Facebook, X, LinkedIn and messengers: the full Open
// Graph and Twitter set, a card of its own (no two pages share one), and that card is a real
// 1200x630 PNG whose declared size and type match the file. The cards themselves are generated
// by `cargo xtask cards` and show the people the page is for (xtask/src/site.rs `cards`).
import fs from 'node:fs';
import { BASE, LIVE, expect, fileFor, siteText, sitemapUrls, test } from './fixtures.mjs';

const urls = sitemapUrls();
const REQUIRED = [
  ['property', 'og:title'],
  ['property', 'og:description'],
  ['property', 'og:url'],
  ['property', 'og:type'],
  ['property', 'og:site_name'],
  ['property', 'og:locale'],
  ['property', 'og:image'],
  ['property', 'og:image:type'],
  ['property', 'og:image:width'],
  ['property', 'og:image:height'],
  ['property', 'og:image:alt'],
  ['name', 'twitter:card'],
  ['name', 'twitter:title'],
  ['name', 'twitter:description'],
  ['name', 'twitter:image'],
  ['name', 'twitter:image:alt'],
];

function metas(html) {
  const out = {};
  for (const m of html.matchAll(/<meta (property|name)="([^"]+)" content="([^"]*)">/g)) out[m[2]] = m[3];
  return out;
}

function htmlOf(url) {
  return siteText(url.slice(BASE.length) + 'index.html');
}

async function bytesOf(url) {
  if (LIVE) return Buffer.from(await (await fetch(url)).arrayBuffer());
  return fs.readFileSync(fileFor(url));
}

test('every page carries the full Open Graph and Twitter set', () => {
  for (const url of urls) {
    const m = metas(htmlOf(url));
    for (const [, key] of REQUIRED) expect(m[key], `${url} ${key}`).toBeTruthy();
    expect(m['og:url'], url).toBe(url);
    expect(m['twitter:card'], url).toBe('summary_large_image');
    expect(m['twitter:image'], url).toBe(m['og:image']);
    expect(m['og:image:alt'].length, `${url} alt`).toBeGreaterThan(m['og:title'].length > 40 ? 30 : 20);
  }
});

test('no two pages share a social card', () => {
  const seen = new Map();
  for (const url of urls) {
    const img = metas(htmlOf(url))['og:image'];
    expect(seen.get(img), `${url} reuses the card of ${seen.get(img)}`).toBeUndefined();
    seen.set(img, url);
  }
  expect(seen.size).toBe(urls.length);
});

test('every card is a 1200x630 PNG as declared', async () => {
  for (const url of urls) {
    const m = metas(htmlOf(url));
    const png = await bytesOf(m['og:image']);
    expect(png.subarray(1, 4).toString('latin1'), m['og:image']).toBe('PNG');
    expect([png.readUInt32BE(16), png.readUInt32BE(20)], m['og:image']).toEqual([
      Number(m['og:image:width']),
      Number(m['og:image:height']),
    ]);
    expect([m['og:image:width'], m['og:image:height'], m['og:image:type']]).toEqual(['1200', '630', 'image/png']);
    // A text-only card of 1200x630 compresses to some 30 KB; a painted person adds far more.
    expect(png.length, `${m['og:image']} looks like it has no illustration`).toBeGreaterThan(80_000);
  }
});

test('a card looks right where it is shared', async ({ page }) => {
  for (const url of [BASE, `${BASE}en/`]) {
    const m = metas(htmlOf(url));
    await page.setViewportSize({ width: 1200, height: 630 });
    await page.goto(m['og:image']);
    const img = page.locator('img');
    await expect(img).toBeVisible();
    expect(await img.evaluate((i) => [i.naturalWidth, i.naturalHeight])).toEqual([1200, 630]);
    await page.screenshot({ path: `test-results/social-card-${url.endsWith('en/') ? 'en' : 'cs'}.png` });
  }
});
