// Every heading of the simulation pages and of the connector family hubs leads somewhere (I0217,
// rule project.every-heading-and-card-leads-to-its-page): to the page that tells more, or to its own
// anchor where no such page exists. The pages come from the sitemap, never from a typed list.
import { BASE, LIVE, expect, fileFor, siteText, sitemapUrls, test } from './fixtures.mjs';

const FAMILY = /^(en\/simulate|simulace|en\/connectors|konektory)\/([^/]+\/)?$/;
const rel = (u) => u.slice(BASE.length);
const pages = sitemapUrls().filter((u) => FAMILY.test(rel(u)));

// The headings that name a part of their own page and have no page that tells more, each with its
// reason. One that gains a page has to leave this list.
const OWN_ANCHOR = new Map([
  ['outcome-h', 'how this run ended: told on this page only'],
  ['record-h', 'the engine record of this run: on this page only'],
  ['follow', 'the project on GitHub: its two links stand under the heading'],
  ['editor-h', 'the plan editor is this page'],
  ['editor-unread-h', 'a part of the editor'],
  ['editor-issues-h', 'a part of the editor'],
  ['editor-warnings-h', 'a part of the editor'],
  ['editor-graph-h', 'a part of the editor'],
  ['editor-words-h', 'a part of the editor'],
  ['limits-h', 'what is real in the run with your own keys: told on this page only'],
  ['path-h', 'the run with your own keys is this page'],
  ['own-record', 'the engine record of the run with your own keys: on this page only'],
  ['parts', 'what every finished connector has: the table under it is told on this page only'],
  ['cmp', 'the comparison the reader put together on this page'],
  ['browse', 'the facets under it each have a page'],
  ['read-in', 'the pages whose text tells of this run: gathered on this page only'],
]);

test('the sitemap lists the simulations and the family hubs in both languages', () => {
  const en = pages.filter((u) => rel(u).startsWith('en/'));
  expect(en.length).toBeGreaterThan(10);
  expect(pages.length).toBe(en.length * 2);
});

for (const url of pages) {
  test(`every heading leads somewhere: ${rel(url)}`, async ({ page }) => {
    await page.goto(url);
    const heads = await page.locator('main').evaluate((main) => [...main.querySelectorAll('h2, h3')].map((h) => {
      const a = h.closest('a[href]') || h.querySelector('a[href]');
      return { id: h.id || h.closest('[id]')?.id || '', text: h.textContent.trim().replace(/\s+/g, ' '), href: a && a.href, article: !!h.closest('[data-article]'), only: !a || a.contains(h) || h.children.length === 1 };
    }));
    expect(heads.filter((h) => !h.href).map((h) => h.text), 'headings that are no link').toEqual([]);
    expect(heads.filter((h) => !h.only).map((h) => h.text), 'the link is not the only element').toEqual([]);
    for (const h of heads) {
      const [target, anchor] = h.href.split('#');
      const own = target === page.url().split('#')[0];
      // The long text of a page is told on that page only, so each of its headings is its own anchor.
      expect(own, `${h.text} (#${h.id}) leads to ${h.href}`).toBe(h.article || OWN_ANCHOR.has(h.id));
      if (h.article) expect(anchor, h.text).toBe(h.id);
      if (!LIVE && target.startsWith(BASE)) expect(fileFor(target), h.href).not.toBeNull();
      if (anchor && target.startsWith(BASE)) expect(siteText(`${rel(target)}index.html`), h.href).toContain(`id="${anchor}"`);
    }
    expect(page.consoleErrors).toEqual([]);
  });
}
