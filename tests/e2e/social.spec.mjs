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

/** The bytes of a card: from the build, or from production with siteText's patience. */
async function bytesOf(url) {
  if (!LIVE) return fs.readFileSync(fileFor(url));
  for (let left = 3; ; left -= 1) {
    const r = await fetch(url).catch((e) => ({ ok: false, status: String(e) }));
    if (r.ok) return Buffer.from(await r.arrayBuffer());
    if (!left) throw new Error(`${url}: ${r.status}`);
    await new Promise((go) => setTimeout(go, 2000));
  }
}

/** Eight at a time: one by one, production's hundreds of cards outlast the time limit. */
async function eachOf(list, act) {
  const queue = list.entries();
  await Promise.all(Array.from({ length: 8 }, async () => {
    for (const [i, x] of queue) await act(x, i);
  }));
}

/** The tags of every page, read once, in the order of the sitemap. */
const tags = [];
test.beforeAll(() => {
  for (const url of urls) tags.push(metas(siteText(`${url.slice(BASE.length)}index.html`)));
});

test('every page carries the full Open Graph and Twitter set', () => {
  test.slow(); // walks a whole section of the site
  for (const [i, url] of urls.entries()) {
    const m = tags[i];
    for (const [, key] of REQUIRED) expect(m[key], `${url} ${key}`).toBeTruthy();
    expect(m['og:url'], url).toBe(url);
    expect(m['twitter:card'], url).toBe('summary_large_image');
    expect(m['twitter:image'], url).toBe(m['og:image']);
    expect(m['og:image:alt'].length, `${url} alt`).toBeGreaterThan(m['og:title'].length > 40 ? 30 : 20);
  }
});

test('no two pages share a social card', () => {
  const seen = new Map();
  for (const [i, url] of urls.entries()) {
    const img = tags[i]['og:image'];
    expect(seen.get(img), `${url} reuses the card of ${seen.get(img)}`).toBeUndefined();
    seen.set(img, url);
  }
  expect(seen.size).toBe(urls.length);
});

test('every card is a 1200x630 PNG as declared', async () => {
  await eachOf(tags, async (m) => {
    const png = await bytesOf(m['og:image']);
    expect(png.subarray(1, 4).toString('latin1'), m['og:image']).toBe('PNG');
    expect([png.readUInt32BE(16), png.readUInt32BE(20)], m['og:image']).toEqual([
      Number(m['og:image:width']),
      Number(m['og:image:height']),
    ]);
    expect([m['og:image:width'], m['og:image:height'], m['og:image:type']]).toEqual(['1200', '630', 'image/png']);
    // A text-only card of 1200x630 compresses to some 30 KB; a painted person adds far more.
    expect(png.length, `${m['og:image']} looks like it has no illustration`).toBeGreaterThan(80_000);
  });
});

test('a card looks right where it is shared', async ({ page }) => {
  for (const url of [BASE, `${BASE}en/`]) {
    const m = tags[urls.indexOf(url)];
    await page.setViewportSize({ width: 1200, height: 630 });
    await page.goto(m['og:image']);
    const img = page.locator('img');
    await expect(img).toBeVisible();
    expect(await img.evaluate((i) => [i.naturalWidth, i.naturalHeight])).toEqual([1200, 630]);
    await page.screenshot({ path: `test-results/social-card-${url.endsWith('en/') ? 'en' : 'cs'}.png` });
  }
});
