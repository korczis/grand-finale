// llms-full.txt on the built site (issue I0021): it has every page of the sitemap once, under the title
// the page shows, in the part of its language, and llms.txt leads to it.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

test('llms-full.txt has the text of every page, and llms.txt leads to it', async () => {
  const text = siteText('llms-full.txt');
  const lines = text.split('\n');
  // One part per language, each in the order of the sitemap.
  const inEnglish = (u) => u.startsWith(`${BASE}en/`);
  const pages = sitemapUrls();
  expect(lines.filter((l) => l.startsWith(BASE))).toEqual([...pages.filter((u) => !inEnglish(u)), ...pages.filter(inEnglish)]);
  expect(text.match(/^# /gm)).toHaveLength(3);
  const english = text.indexOf('\n# English\n');
  const czech = text.indexOf('\n# Čeština\n');
  for (const url of sitemapUrls()) {
    const at = text.indexOf(`\n${url}\n`);
    expect(url.startsWith(`${BASE}en/`) ? at > english && (czech < english || at < czech) : at > czech && (english < czech || at < english), url).toBe(true);
  }
  expect(siteText('llms.txt')).toContain('/llms-full.txt)');
});

for (const url of sitemapUrls().filter((u, i, all) => all.findIndex((v) => v.replace(/[^/]+\/$/, '') === u.replace(/[^/]+\/$/, '')) === i)) {
  test(`llms-full.txt gives ${url.slice(BASE.length) || 'the landing'} the title its reader sees`, async ({ page }) => {
    await page.goto(url);
    const title = (await page.locator('main h1').first().innerText()).replace(/\s+/g, ' ').trim();
    const part = siteText('llms-full.txt').split(`\n${url}\n`)[0];
    expect(part.slice(part.lastIndexOf('\n## ') + 4).trim().toLowerCase()).toBe(title.toLowerCase());
  });
}
