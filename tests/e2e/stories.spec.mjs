// Every scenario tells its story in four lengths (I0193): a sentence on its card, a lead under the
// title, a paragraph in the story view and a sheet that prints on exactly one A4 page.
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, test } from './fixtures.mjs';

const read = (f) => readFileSync(path.join(ROOT, f), 'utf8');
const text = (block, key) => block.match(new RegExp(`^${key} = "(.*)"$`, 'm'))[1].replaceAll('\\"', '"');
const blocks = (f, head) => read(f).split(`\n[[${head}]]\n`).slice(1);
const told = Object.fromEntries(blocks('registry/stories.toml', 'story').map((b) => [text(b, 'use_case'), b]));
const cases = blocks('registry/use_cases.toml', 'use_case').map((b) => ({ id: text(b, 'id'), cs: text(b, 'slug_cs'), en: text(b, 'slug_en') }));
const LIST = { cs: 'scenare/', en: 'en/use-cases/' };
const PARTS = ['stakes', 'setup', 'course', 'limit'];
const pdfPages = (pdf) => (pdf.toString('latin1').match(/\/Type\s*\/Page\b(?!s)/g) || []).length;

test('the story registry and the scenario pages cover each other', () => {
  expect(Object.keys(told).sort()).toEqual(cases.map((c) => c.id).sort());
  expect(readdirSync(path.join(ROOT, 'site/content/scenare')).filter((f) => !f.startsWith('_') && f.endsWith('.md'))).toHaveLength(cases.length);
});

for (const [lang, list] of Object.entries(LIST)) {
  test(`each length of a story is where a reader needs it (${lang})`, async ({ page }) => {
    await page.goto(BASE + list);
    for (const c of cases) {
      await expect(page.locator(`main a[href$="/${c[lang]}/"]`).first(), c.id).toContainText(text(told[c.id], `${lang}.sentence`));
    }
    for (const c of cases) {
      const t = (key) => text(told[c.id], `${lang}.${key}`);
      await page.goto(`${BASE}${list}${c[lang]}/`);
      await expect(page.locator('[data-perex]'), c.id).toHaveText(t('perex'));
      await expect(page.locator('[data-paragraph]'), c.id).toHaveText(t('paragraph'));
      await page.locator('[data-open-a4]').click();
      await expect(page.locator('[data-sheet]'), c.id).toBeVisible();
      expect(new URL(page.url()).searchParams.get('view')).toBe('a4');
      for (const part of PARTS) await expect(page.locator(`[data-sheet-part="${part}"] p`), c.id).toHaveText(t(part));
      // The rest of the sheet is the engine's: as many exceptions as the decision table has, and
      // no moment the record does not show.
      await expect(page.locator('[data-sheet-else] dt'), c.id).toHaveCount(await page.locator('#view-decisions [data-row]').count() - 1);
      const times = await page.locator('#view-audit ol > li').allTextContents();
      for (const m of await page.locator('[data-sheet-moments] li > span:first-child').allTextContents()) {
        expect(times.some((x) => x.includes(m)), `${c.id} ${m}`).toBe(true);
      }
    }
    expect(page.consoleErrors).toEqual([]);
  });

  test(`every story prints on exactly one A4 page (${lang})`, async ({ page }) => {
    for (const c of cases) {
      await page.goto(`${BASE}${list}${c[lang]}/`);
      const pdf = await page.pdf({ preferCSSPageSize: true });
      expect(pdfPages(pdf), c.id).toBe(1);
      const [, w, h] = pdf.toString('latin1').match(/\/MediaBox\s*\[\s*0 0 ([\d.]+) ([\d.]+)/);
      expect([Math.round(w), Math.round(h)], c.id).toEqual([595, 842]);
    }
  });
}

test('printing shows the sheet alone, black on white, from any view and in the dark theme', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('color-theme', 'dark'));
  await page.goto(`${BASE}scenare/predani-digitalniho-archivu/?view=flow`);
  await expect(page.locator('#view-flow')).toBeVisible();
  await page.emulateMedia({ media: 'print' });
  await expect(page.locator('[data-sheet]')).toBeVisible();
  for (const gone of ['h1', '[role=tablist]', '#view-flow', 'nav', 'footer', '[data-print]']) await expect(page.locator(gone).first(), gone).toBeHidden();
  const ink = await page.locator('[data-sheet] h3, [data-sheet] p, [data-sheet] li').evaluateAll((all) => [...new Set(all.map((x) => getComputedStyle(x).color))]);
  expect(ink).toEqual(['rgb(0, 0, 0)']);
});

test('the print button opens the print dialog of the browser', async ({ page }) => {
  await page.addInitScript(() => { window.print = () => { document.body.dataset.printed = 'yes'; }; });
  await page.goto(`${BASE}en/use-cases/late-reply/?view=a4`);
  await page.locator('[data-print]').click();
  await expect(page.locator('body')).toHaveAttribute('data-printed', 'yes');
});
