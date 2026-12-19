// I0190: the project told at five lengths. The short ones are copied as plain text, the page and
// the paper are read, and the paper's tables, figure, sources and links lead somewhere.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, siteText, test } from './fixtures.mjs';

const PAGES = {
  cs: { about: 'o-projektu/', paper: 'o-projektu/clanek/', title: 'O projektu', copied: 'Zkopírováno' },
  en: { about: 'en/about/', paper: 'en/about/paper/', title: 'About', copied: 'Copied' },
};

for (const [lang, p] of Object.entries(PAGES)) {
  test(`about ${lang}: five lengths, each longer than the one before`, async ({ page }) => {
    await page.goto(BASE + p.about);
    await expect(page.locator('h1')).toHaveText(p.title);
    const depths = page.locator('[data-depths] [data-depth]');
    await expect(depths).toHaveCount(5);
    const lengths = [];
    for (const id of ['sentence', 'perex', 'paragraph']) {
      const text = (await page.locator(`[data-text=${id}]`).textContent()).trim();
      expect(text).not.toMatch(/\{\{|\[\[|undefined/);
      lengths.push(text.length);
    }
    lengths.push((await page.locator('[data-about-page]').textContent()).length);
    await page.locator('[data-depth=page]').click();
    await expect(page.locator('#page-h')).toBeInViewport();
    await page.locator('[data-depth=paper]').click();
    await expect(page).toHaveURL(BASE + p.paper);
    lengths.push((await page.locator('[data-paper]').textContent()).length);
    expect([...lengths].sort((a, b) => a - b)).toEqual(lengths);
  });

  test(`about ${lang}: a short text is copied as it reads`, async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: new URL(BASE).origin });
    await page.goto(BASE + p.about);
    const button = page.locator('[data-copy=perex]');
    await button.click();
    await expect(button).toContainText(p.copied);
    const text = await page.evaluate(() => navigator.clipboard.readText());
    expect(text).toBe(await page.locator('[data-text=perex]').textContent());
  });

  test(`about ${lang}: every number leads to what it counts`, async ({ page }) => {
    await page.goto(BASE + p.about);
    const facts = await page.locator('[data-facts] a').evaluateAll((as) => as.map((a) => [a.href, a.firstElementChild.textContent]));
    expect(facts.length).toBe(4);
    for (const [href, n] of facts) {
      expect(Number(n), href).toBeGreaterThan(0);
      await page.goto(href);
      const hash = new URL(href).hash;
      if (hash) await expect(page.locator(hash)).toBeVisible();
    }
  });

  // What the site calls proven leads to the theorem: as many links as the number says, each to the
  // line of the Lean file where that theorem stands (I0053).
  test(`about ${lang}: each invariant called proven links its theorem`, async ({ page }) => {
    await page.goto(BASE + p.about);
    const fact = page.locator('[data-facts] a[href$="#proofs"]');
    const n = Number(await fact.locator('> :first-child').textContent());
    await fact.click();
    await expect(page.locator('#proofs')).toBeInViewport();
    const links = await page.locator('[data-paper] article a[href*="/formal/"][href*="#L"]').evaluateAll((as) => as.map((a) => a.getAttribute('href')));
    expect(links).toHaveLength(n);
    expect(new Set(links).size).toBe(n);
    for (const href of links) {
      const [, file, line] = href.match(/\/blob\/main\/([^#]+)#L(\d+)$/);
      expect(readFileSync(path.join(ROOT, file), 'utf8').split('\n')[line - 1], href).toMatch(/^theorem inv0\d\d_/);
    }
  });

  test(`paper ${lang}: contents, tables, sources and citation`, async ({ page }) => {
    await page.goto(BASE + p.paper);
    const toc = await page.locator('[data-paper-toc] a').evaluateAll((as) => as.map((a) => a.hash));
    expect(toc.length).toBeGreaterThanOrEqual(15);
    for (const h of toc) await expect(page.locator(h), h).toHaveCount(1);
    const heads = await page.locator('[data-paper] article h2').allTextContents();
    expect(heads.map((h) => parseInt(h, 10))).toEqual(heads.map((_, i) => i + 1));
    const tables = page.locator('[data-paper] article table');
    expect(await tables.count()).toBeGreaterThanOrEqual(7);
    for (const rows of await tables.evaluateAll((ts) => ts.map((t) => [...t.rows].map((r) => r.cells.length)))) {
      expect(rows.length).toBeGreaterThan(2);
      expect(new Set(rows).size, `${rows}`).toBe(1);
    }
    // An identifier in a cell is never broken across lines.
    const broken = await page.locator('[data-paper] article td code').evaluateAll((cs) => cs
      .filter((c) => c.getClientRects().length > 1).map((c) => c.textContent));
    expect(broken).toEqual([]);
    const cited = page.locator('[data-paper] article a[href^="#ref-"]').first();
    const ref = await cited.getAttribute('href');
    await cited.click();
    await expect(page.locator(ref)).toBeInViewport();
    await expect(page.locator('[data-cite]')).toContainText(`url    = {${BASE}${p.paper}}`);
    const ld = await page.locator('script[type="application/ld+json"]').allTextContents();
    const article = ld.map((t) => JSON.parse(t)).find((d) => d['@type'] === 'ScholarlyArticle');
    expect(article.citation.length).toBe(await page.locator('li[id^="ref-"]').count());
  });

  test(`paper ${lang}: the figure is drawn and a result opens its situation`, async ({ page }) => {
    await page.goto(BASE + p.paper);
    const fig = page.locator('[data-paper-figure] [data-graph]');
    await fig.scrollIntoViewIfNeeded();
    await expect(fig).toHaveAttribute('data-dir', /RIGHT|DOWN/, { timeout: 15000 });
    await page.locator('[data-paper] article a[href*="?case=channel-outage"]').click();
    await expect(page.locator('[data-case-select]')).toHaveValue('channel-outage');
  });

  test(`paper ${lang}: a phone never scrolls sideways and print keeps the text alone`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    for (const path of [p.about, p.paper]) {
      await page.goto(BASE + path);
      expect(await page.evaluate(() => document.documentElement.scrollWidth), path).toBeLessThanOrEqual(390);
    }
    await page.evaluate(() => { window.print = () => { window.printed = true; }; });
    await page.locator('[data-print]').click();
    expect(await page.evaluate(() => window.printed)).toBe(true);
    await page.emulateMedia({ media: 'print' });
    await expect(page.locator('#sidebar')).toBeHidden();
    await expect(page.locator('[data-paper-toc]')).toBeHidden();
    await expect(page.locator('[data-paper] article').first()).toBeVisible();
  });
}

test('the table of results agrees with the engine runs the site serves', async ({ page }) => {
  await page.goto(BASE + PAGES.cs.paper);
  const rows = await page.locator('[data-paper] article a[href*="?case="]').evaluateAll((as) => as
    .filter((a) => a.closest('td'))
    .map((a) => [new URL(a.href).searchParams.get('case'), [...a.closest('tr').cells].map((c) => c.textContent.trim())]));
  expect(rows.length).toBeGreaterThanOrEqual(10);
  for (const [id, cells] of rows) {
    const c = JSON.parse(siteText(`gen/cases/${id}.cs.json`));
    expect(cells[0], id).toBe(c.title);
    expect(cells[1], id).toBe(c.end_label);
    expect(c.trace_digest.replace('sha256:', ''), id).toMatch(new RegExp(`^${cells[4]}`));
  }
});
