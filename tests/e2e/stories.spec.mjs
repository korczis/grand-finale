// Every scenario (I0193) and every audience (I0194) tells its story in four lengths: a sentence on
// its card, a lead under the title, a paragraph in the story view and a sheet that prints on
// exactly one A4 page.
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, linkTo, ROOT, test } from './fixtures.mjs';

const read = (f) => readFileSync(path.join(ROOT, f), 'utf8');
const text = (block, key) => block.match(new RegExp(`^${key} = "(.*)"$`, 'm'))[1].replaceAll('\\"', '"');
const blocks = (f, head) => read(f).split(`\n[[${head}]]\n`).slice(1);
const told = Object.fromEntries(blocks('registry/stories.toml', 'story').map((b) => [text(b, 'use_case'), b]));
const cases = blocks('registry/use_cases.toml', 'use_case').map((b) => ({ id: text(b, 'id'), cs: text(b, 'slug_cs'), en: text(b, 'slug_en') }));
const LIST = { cs: 'scenare/', en: 'en/use-cases/' };
const PARTS = ['stakes', 'setup', 'course', 'limit'];
const people = blocks('registry/audiences.toml', 'audience').map((b) => ({ id: text(b, 'id'), cs: text(b, 'slug_cs'), en: text(b, 'slug_en'), use: text(b, 'use_case'), b }));
const HUB = { cs: 'pro-koho/', en: 'en/for/' };
const steps = (b, lang) => JSON.parse(b.match(new RegExp(`^${lang}\\.steps = (.*)$`, 'm'))[1]);
// How much of the A4 page's printable height the sheet fills, laid out as print lays it out:
// 210 mm less 2 x 14 mm wide, 297 mm less 2 x 11 mm tall (styles/app.css, @page sheet).
const sheetFill = async (page) => {
  const size = page.viewportSize();
  await page.setViewportSize({ width: 688, height: 1039 });
  await page.emulateMedia({ media: 'print' });
  const height = await page.locator('[data-sheet]').evaluate((e) => e.getBoundingClientRect().height);
  await page.emulateMedia({ media: null });
  await page.setViewportSize(size);
  return height / 1039;
};
const pdfPages = (pdf) => (pdf.toString('latin1').match(/\/Type\s*\/Page\b(?!s)/g) || []).length;

test('the story registry and the scenario pages cover each other', () => {
  expect(Object.keys(told).sort()).toEqual(cases.map((c) => c.id).sort());
  expect(readdirSync(path.join(ROOT, 'site/content/scenare')).filter((f) => !f.startsWith('_') && f.endsWith('.md'))).toHaveLength(cases.length);
});

for (const [lang, list] of Object.entries(LIST)) {
  test(`each card of the scenarios says the story in a sentence (${lang})`, async ({ page }) => {
    await page.goto(BASE + list);
    for (const c of cases) {
      await expect(page.locator(`main [data-list-item] a >> ${linkTo(`/${c[lang]}/`, '$=')}`).first(), c.id).toContainText(text(told[c.id], `${lang}.sentence`));
    }
    expect(page.consoleErrors).toEqual([]);
  });

  for (const c of cases) {
    test(`each length of a story is where a reader needs it (${lang}): ${c[lang]}`, async ({ page }) => {
      const t = (key) => text(told[c.id], `${lang}.${key}`);
      await page.goto(`${BASE}${list}${c[lang]}/`);
      await expect(page.locator('[data-perex]'), c.id).toHaveText(t('perex'));
      await expect(page.locator('[data-paragraph]'), c.id).toHaveText(t('paragraph'));
      await page.locator('[data-open-a4]').click();
      await expect(page.locator('[data-sheet]'), c.id).toBeVisible();
      expect(new URL(page.url()).searchParams.get('view')).toBe('a4');
      for (const part of PARTS) await expect(page.locator(`[data-sheet-part="${part}"] p`), c.id).toHaveText(t(part));
      // The rest of the sheet is the engine's: as many exceptions as the decision table has, and
      // no moment the timeline does not show.
      await expect(page.locator('[data-sheet-else] dt'), c.id).toHaveCount(await page.locator('#view-decisions [data-row]').count() - 1);
      const times = await page.locator('#view-timeline [data-when] > a').allTextContents();
      for (const m of await page.locator('[data-sheet-moments] li > span:first-child').allTextContents()) {
        expect(times.some((x) => x.includes(m)), `${c.id} ${m}`).toBe(true);
      }
      expect(page.consoleErrors).toEqual([]);
    });
  }

  test(`each card of the audiences says their story in a sentence (${lang})`, async ({ page }) => {
    await page.goto(BASE + HUB[lang]);
    for (const a of people) {
      await expect(page.locator(`main [data-list-item] a >> ${linkTo(`/${a[lang]}/`, '$=')}`).first(), a.id).toContainText(text(a.b, `${lang}.sentence`));
    }
    expect(page.consoleErrors).toEqual([]);
  });

  for (const a of people) {
    test(`an audience tells its own story of a run in the same four lengths (${lang}): ${a[lang]}`, async ({ page }) => {
      const t = (key) => text(a.b, `${lang}.${key}`);
      await page.goto(`${BASE}${HUB[lang]}${a[lang]}/`);
      await expect(page.locator('[data-perex]'), a.id).toHaveText(t('perex'));
      await expect(page.locator('[data-paragraph]'), a.id).toHaveText(t('situation'));
      await expect(page.locator('[data-sheet]'), a.id).toBeHidden();
      await page.locator('[data-open-a4]').click();
      await expect(page.locator('[data-sheet]'), a.id).toBeVisible();
      await expect(page.locator('#story'), a.id).toBeHidden();
      for (const [part, key] of [['stakes', 'situation'], ['setup', 'helps'], ['decision', 'decision'], ['limit', 'limit']]) {
        await expect(page.locator(`[data-sheet-part="${part}"] p`), `${a.id} ${part}`).toHaveText(t(key));
      }
      await expect(page.locator('[data-sheet-part=course] li'), a.id).toHaveText(steps(a.b, lang));
      await expect(page.locator('[data-sheet-else] dd'), a.id).toHaveText(['on_confirm', 'on_unknown', 'on_effect'].map(t));
      // A card says two different things: what happens to the person, and who finds themselves here.
      expect(t('you_if').includes(t('sentence').split(' ').slice(1, 6).join(' ')), a.id).toBe(false);
      // The moments and the source are those of the scenario the audience's plan plays.
      const run = async () => [await page.locator('[data-sheet-moments] li').allTextContents(), await page.locator('[data-sheet-source] .font-mono').textContent()];
      const mine = await run();
      await page.goto(`${BASE}${list}${cases.find((c) => c.id === a.use)[lang]}/`);
      expect(mine, a.id).toEqual(await run());
      expect(page.consoleErrors).toEqual([]);
    });
  }

  // The site uses the reader's own system font, so the sheet must also fit in a wide one.
  for (const [font, css] of [['the system font', ''], ['a wide font', "* { font-family: Verdana, 'DejaVu Sans', sans-serif !important; }"]]) {
    for (const at of [...cases.map((x) => `${list}${x[lang]}/`), ...people.map((x) => `${HUB[lang]}${x[lang]}/`)]) {
      test(`every story prints on exactly one A4 page in ${font}: ${at}`, async ({ page }) => {
        await page.goto(BASE + at);
        if (css) await page.addStyleTag({ content: css });
        const pdf = await page.pdf({ preferCSSPageSize: true });
        expect(pdfPages(pdf), c.id).toBe(1);
        // The sheet keeps room for a font a little taller than this machine's: Linux's system font
        // took D05's English sheet onto a second page that macOS fitted at 96 % (run 50472974628).
        if (!css) expect(await sheetFill(page), `${c.id} leaves room on its page`).toBeLessThanOrEqual(0.95);
        const [, w, h] = pdf.toString('latin1').match(/\/MediaBox\s*\[\s*0 0 ([\d.]+) ([\d.]+)/);
        expect([Math.round(w), Math.round(h)]).toEqual([595, 842]);
      });
    }
  }

  // Whatever view the reader has open, in the dark theme too, the same single sheet is printed.
  for (const at of [...cases.map((x) => `${list}${x[lang]}/`), ...people.map((x) => `${HUB[lang]}${x[lang]}/`)]) {
    test(`a story prints as one page from every view in the dark theme: ${at}`, async ({ page }) => {
      await page.addInitScript(() => localStorage.setItem('color-theme', 'dark'));
      await page.goto(BASE + at);
      await expect(page.locator('html')).toHaveClass(/dark/);
      const views = await page.locator('[data-tab]').evaluateAll((tabs) => tabs.map((x) => x.dataset.tab));
      expect(views).toContain('a4');
      for (const view of views) {
        await page.locator(`[data-tab="${view}"]`).click();
        await expect(page.locator(`[data-tab="${view}"]`)).toHaveAttribute('aria-selected', 'true');
        expect(pdfPages(await page.pdf({ preferCSSPageSize: true })), view).toBe(1);
      }
    });
  }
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

test('an audience page has no steps to play, so a step in its address changes nothing', async ({ page }) => {
  await page.goto(`${BASE}pro-koho/digitalni-pozustalost/?step=3`);
  await expect(page.locator('#story')).toBeVisible();
  await expect(page.locator('[data-tab=story]')).toHaveAttribute('aria-selected', 'true');
  expect(page.consoleErrors).toEqual([]);
});

test('the print button opens the print dialog of the browser', async ({ page }) => {
  await page.addInitScript(() => { window.print = () => { document.body.dataset.printed = 'yes'; }; });
  await page.goto(`${BASE}en/use-cases/late-reply/?view=a4`);
  await page.locator('[data-print]').click();
  await expect(page.locator('body')).toHaveAttribute('data-printed', 'yes');
});
