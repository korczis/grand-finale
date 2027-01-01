// I0190: the project told at five lengths. The short ones are copied as plain text, the page and
// the paper are read, and the paper's tables, figure, sources and links lead somewhere.
import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { BASE, expect, ROOT, siteText, test } from './fixtures.mjs';

const PAGES = {
  cs: { about: 'o-projektu/', paper: 'o-projektu/clanek/', proofs: 'dukazy/', title: 'O projektu', copied: 'Zkopírováno' },
  en: { about: 'en/about/', paper: 'en/about/paper/', proofs: 'en/proofs/', title: 'About', copied: 'Copied' },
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

  // What the paper calls proven leads to the page of its proof, one link per invariant (I0053).
  test(`paper ${lang}: each invariant leads to the page of its proof`, async ({ page }) => {
    const { invariant } = parse(fs.readFileSync(path.join(ROOT, 'formal/invariants.toml'), 'utf8'));
    await page.goto(BASE + p.paper);
    const rows = page.locator('[data-paper] article tr:has(td:first-child + td a)').filter({ hasText: /^\s*INV-/ });
    await expect(rows).toHaveCount(invariant.length);
    for (const i of invariant) {
      const link = rows.filter({ hasText: i.id }).locator('a');
      await expect(link, i.id).toLinkTo(`${BASE}${p.proofs}${i[`slug_${lang}`]}/`);
    }
    await rows.first().locator('a').click();
    await expect(page.locator('[data-theorem]')).toBeVisible();
    expect(page.consoleErrors).toEqual([]);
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

  test(`paper ${lang}: a table wider than a phone is scrolled by the keyboard`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(BASE + p.paper);
    const tables = page.locator('[data-paper] article table');
    const wide = await tables.evaluateAll((ts) => ts.flatMap((t, i) => (t.scrollWidth > t.clientWidth ? [i] : [])));
    expect(wide.length).toBeGreaterThan(0);
    for (const i of wide) {
      await tables.nth(i).focus();
      await expect(tables.nth(i)).toBeFocused();
      await page.keyboard.press('ArrowRight');
      await expect.poll(() => tables.nth(i).evaluate((t) => t.scrollLeft)).toBeGreaterThan(0);
    }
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

// I0472: the author's page names the handle and public links only, and lists the author's projects
// from registry/author-projects.json, each marked by what it is to this project.
const SNAPSHOT = JSON.parse(fs.readFileSync(new URL('../../registry/author-projects.json', import.meta.url), 'utf8'));
const BUILT_ON = ['https://korczis.github.io/algoglyph/', 'https://majordomus.dev'];
// This site's addresses, the current one first: the snapshot may name it at a former one (I0473).
const SITE = parse(fs.readFileSync(new URL('../../registry/site.toml', import.meta.url), 'utf8'));
const ADDRESSES = [SITE.base_url, ...(SITE.former ?? [])].map((a) => a.replace(/\/?$/, '/'));
/** Where the page links a project: one of this site at the address it is served from now. */
const linked = (url) => {
  const at = ADDRESSES.find((a) => url.startsWith(a));
  return at ? BASE + url.slice(at.length) : url;
};
const OTHERS = SNAPSHOT.projects.filter((p) => linked(p.url) === p.url && !BUILT_ON.includes(p.url));
const AUTHOR = {
  cs: { about: 'o-projektu/', path: 'o-projektu/autor/', title: 'Autor' },
  en: { about: 'en/about/', path: 'en/about/author/', title: 'The author' },
};

for (const [lang, a] of Object.entries(AUTHOR)) {
  test(`author ${lang}: the handle, public links and every project, nothing personal`, async ({ page }) => {
    await page.goto(BASE + a.about);
    await page.locator('[data-author-link]').click();
    await expect(page).toHaveURL(BASE + a.path);
    await expect(page.locator('h1')).toHaveText('korczis');
    const ld = await page.locator('script[type="application/ld+json"]').evaluateAll((s) => s.map((x) => JSON.parse(x.textContent)));
    const profile = ld.find((x) => x['@type'] === 'ProfilePage');
    expect(profile.mainEntity).toMatchObject({ '@type': 'Person', name: 'korczis', url: 'https://github.com/korczis' });
    const links = await page.locator('[data-links] a').evaluateAll((l) => l.map((x) => x.href));
    expect(links).toEqual(['https://github.com/korczis', 'https://korczis.github.io/', 'https://github.com/korczis/grand-finale']);
    const n = SNAPSHOT.projects.length;
    await expect(page.locator('[data-lead]')).toContainText(String(n));
    await expect(page.locator('[data-projects="this"] [data-project]')).toHaveCount(1);
    await expect(page.locator('[data-projects="built_with"] [data-project]')).toHaveCount(2);
    const evidence = await page.locator('[data-projects="built_with"] [data-evidence]').allInnerTexts();
    expect(evidence.sort()).toEqual(['.ai/manifest.yaml', 'Cargo.lock']);
    await expect(page.locator('[data-projects="other"] [data-project]')).toHaveCount(OTHERS.length);
    // Where each link leads, resolved against the page: this site's own link is relative (I0490).
    const hrefs = await page.locator('[data-project] > a').evaluateAll((l) => l.map((x) => x.href));
    expect(hrefs.sort()).toEqual(SNAPSHOT.projects.map((p) => new URL(linked(p.url)).href).sort());
    // The snapshot names this site at its former address; the page links it where it is now.
    expect(SNAPSHOT.projects.some((p) => linked(p.url) !== p.url)).toBe(true);
    await expect(page.locator('[data-source] time')).toHaveAttribute('datetime', SNAPSHOT.modified);
    await expect(page.locator('[data-source]')).toHaveAttribute('data-source-url', SNAPSHOT.sources[lang]);
    const text = await page.locator('main').innerText();
    expect(text).not.toMatch(/@|linkedin/i);
  });

  test(`author ${lang}: the filter narrows the projects, and a phone never scrolls sideways`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(BASE + a.path);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    const shown = page.locator('[data-projects="other"] [data-project]:visible');
    const all = await shown.count();
    const rust = OTHERS.filter((p) => `${p[lang].name} ${p[lang].description} ${p.keywords.join(' ')}`.toLowerCase().includes('rust')).length;
    await page.locator('[data-project-filter]').fill('Rust');
    await expect(shown).toHaveCount(rust);
    expect(rust).toBeLessThan(all);
    await page.locator('[data-project-filter]').fill('no such project anywhere');
    await expect(shown).toHaveCount(0);
    await page.locator('[data-project-filter]').fill('');
    await expect(shown).toHaveCount(all);
  });
}
