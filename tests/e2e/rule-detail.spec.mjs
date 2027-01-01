// Every box opens to its derived detail (I0451, xtask/src/rule_detail.rs): each card of the rules
// index and, on every rule page, each row of the rule's table, each example, each engine rule id,
// each piece of evidence and each use case it decided in. A box opens with a click, a key or a tap,
// also without JavaScript, and shows every fact its front matter carries, each with its source.
// The facts are checked against what they were derived from: the scenario's events, the line of
// code that names an engine rule, the function's own line, the trace's digest.
import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { readRecords } from '../../scripts/page-inventory.mjs';
import { BASE, ROOT, expect, test } from './fixtures.mjs';

const rules = parse(fs.readFileSync(path.join(ROOT, 'registry/rules.toml'), 'utf8')).rule;
const records = readRecords(path.join(ROOT, 'site/content'));
const front = (rel) => records.get(rel).front.extra;
const pageOf = (r, lang) => (lang === 'cs' ? `pravidla/${r.slug_cs}/` : `en/rules/${r.slug_en}/`);
const TABLE = ['trigger', 'conditions', 'authority', 'deadline', 'result', 'exceptions'];
const fileLine = (href) => {
  const [, file, line] = /\/blob\/main\/([^#]+)#L(\d+)$/.exec(href);
  return fs.readFileSync(path.join(ROOT, file), 'utf8').split('\n')[Number(line) - 1];
};

/** Opens a box by its summary and checks it shows every fact of `detail`, each with its source. */
async function opens(box, detail, how = 'click') {
  const d = box.locator('[data-box-detail]').first();
  const summary = d.locator('summary');
  await expect(d).not.toHaveAttribute('open');
  const { height } = await summary.boundingBox();
  expect(height, 'a tap target').toBeGreaterThanOrEqual(44);
  if (how === 'key') {
    await summary.focus();
    await summary.press('Enter');
  } else if (how === 'tap') await summary.tap();
  else await summary.click();
  await expect(d).toHaveAttribute('open', '');
  // Every fact read in one pass: a check per fact and field cost a round trip each, and a page
  // of 22 cards ran past the 30 s a test has on CI's runner (run 50454263709).
  const shown = await d.locator('[data-box-fact]').evaluateAll((facts) => facts.map((f) => {
    const first = f.querySelector('li');
    const box = first?.getBoundingClientRect();
    return {
      id: f.dataset.boxFact,
      label: f.querySelector('dt')?.textContent.trim(),
      items: f.querySelectorAll('li').length,
      source: f.querySelector('[data-box-source] code')?.textContent.trim(),
      visible: Boolean(box && box.width > 0 && box.height > 0 && getComputedStyle(first).visibility !== 'hidden'),
    };
  }));
  expect(shown).toEqual(detail.facts.map((f) => ({
    id: f.id, label: f.label, items: f.items.length, source: f.source, visible: true,
  })));
  return d;
}

for (const [lang, list] of [['cs', 'pravidla/'], ['en', 'en/rules/']]) {
  test(`every card of the rules index opens to its derived detail: ${list}`, async ({ page }) => {
    await page.goto(BASE + list);
    const { items } = front(list);
    const cards = page.locator('main li:has(> div > [data-box-detail])');
    await expect(cards).toHaveCount(rules.length);
    for (const [i, it] of items.entries()) {
      const card = cards.nth(i);
      await expect(card.locator(':scope > a')).toLinkTo(BASE + it.path);
      const d = await opens(card, it.detail);
      // Where it is enforced: the very line of the function and of the test.
      const files = d.locator('[data-box-fact="enforced"] a');
      for (const href of await files.evaluateAll((as) => as.map((a) => a.href))) {
        const name = it.detail.facts.find((f) => f.id === 'enforced').items.find((x) => x.url === href).code;
        expect(fileLine(href), href).toMatch(new RegExp(`\\bfn ${name}\\b`));
      }
      // Where it decided: the first step of each simulation, as the traces give it.
      const decides = it.detail.facts.find((f) => f.id === 'decides')?.items ?? [];
      await expect(d.locator('[data-box-fact="decides"] a[href*="?step="]')).toHaveCount(decides.length);
    }
    expect(page.consoleErrors).toEqual([]);
  });

  for (const r of rules) {
    test(`every box of the rule page opens to its derived detail: ${pageOf(r, lang)}`, async ({ page }) => {
      test.slow(); // opens every box of the page
      const at = pageOf(r, lang);
      const { detail } = front(at);
      await page.goto(BASE + at);
      // The rows of the table keep their ids.
      for (const key of TABLE) {
        const d = await opens(page.locator(`[data-rule-fields] > #${key}`), detail.rows[key]);
        await expect(d.locator('[data-box-fact="source"] [data-box-code]')).toHaveText(`${r.id} · ${lang}.${key}`);
      }
      // Each example: every event of its scenario and the digests of its run.
      const examples = page.locator('[data-example]');
      for (const [n, ex] of detail.examples.entries()) {
        await expect(examples).toHaveCount(detail.examples.length);
        const d = await opens(examples.nth(n), ex);
        // The run the engine was given: the scenario's events, as changed for the example.
        const { scenario, changes, events } = front(at).examples[n];
        const given = JSON.parse(fs.readFileSync(path.join(ROOT, `fixtures/scenarios/${scenario}.scenario.json`), 'utf8')).events;
        await expect(d.locator('[data-box-fact="events"] li')).toHaveCount(events.length);
        if (!changes.length) expect(events.length).toBe(given.length);
        await expect(d.locator('[data-box-fact="digest"] code').first()).toHaveText(/^sha256:[0-9a-f]{64}$/);
      }
      // Each engine rule id: the lines of code that name it.
      const engine = page.locator('#engine [data-engine-rule]');
      await expect(engine).toHaveCount(r.engine_rules.length);
      for (const [i, e] of detail.engine.entries()) {
        await expect(engine.nth(i)).toHaveAttribute('data-engine-rule', r.engine_rules[i]);
        const d = await opens(engine.nth(i), e.detail);
        for (const href of await d.locator('[data-box-fact="code"] a').evaluateAll((as) => as.map((a) => a.href))) {
          expect(fileLine(href), href).toContain(`"${e.id}`);
        }
      }
      // The evidence: the function's own line, the source, the tests and the ADR.
      const evidence = page.locator('#evidence dd:has(> [data-box-detail])');
      const order = ['function', 'test', 'source', 'tests', 'adr'].filter((k) => k in detail.evidence);
      await expect(evidence).toHaveCount(order.length);
      for (const [i, k] of order.entries()) {
        const d = await opens(evidence.nth(i), detail.evidence[k]);
        if (k === 'function') {
          const href = await d.locator('[data-box-fact="signature"] a').getAttribute('href');
          expect(fileLine(href)).toContain(`fn ${r.function}`);
        }
      }
      // Each use case it decided in: every step, leading to the step itself.
      const applied = page.locator('#applied li.gf-card');
      for (const [i, u] of front(at).applied.entries()) {
        const d = await opens(applied.nth(i), detail.applied[u.id]);
        await expect(d.locator('[data-box-fact="steps"] a[href*="?step="]')).toHaveCount(u.steps.length);
      }
      expect(page.consoleErrors).toEqual([]);
    });
  }
}

test.describe('on a phone, without JavaScript', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, javaScriptEnabled: false });
  const two = rules.filter((r) => ['activity-is-not-confirmation', 'quorum-of-friends'].includes(r.id));
  for (const lang of ['cs', 'en']) {
    for (const at of [lang === 'cs' ? 'pravidla/' : 'en/rules/', ...two.map((r) => pageOf(r, lang))]) {
      test(`${at}: every box opens by a tap and the page never scrolls sideways`, async ({ page }) => {
        await page.goto(BASE + at);
        const all = page.locator('[data-box-detail]');
        expect(await all.count()).toBeGreaterThanOrEqual(at.endsWith('rules/') || at === 'pravidla/' ? rules.length : TABLE.length);
        for (let i = 0; i < await all.count(); i += 1) {
          await all.nth(i).locator('summary').tap();
          await expect(all.nth(i)).toHaveAttribute('open', '');
          await expect(all.nth(i).locator('[data-box-fact]').first()).toBeVisible();
        }
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
        // An opened box gets the width of the page's column, not of a table cell beside its
        // label: at 390 px a row's detail squeezed into about 150 px broke words mid-syllable.
        const narrow = await all.evaluateAll((boxes) => boxes
          .map((b) => Math.round(b.getBoundingClientRect().width))
          .filter((w) => w < 280));
        expect(narrow, 'boxes narrower than 280 px on a 390 px phone').toEqual([]);
      });
    }
  }
});

test('a box opens from the keyboard and closes again', async ({ page }) => {
  const r = rules.find((x) => x.id === 'activity-is-not-confirmation');
  const at = pageOf(r, 'en');
  await page.goto(BASE + at);
  const d = await opens(page.locator('[data-rule-fields] > #result'), front(at).detail.rows.result, 'key');
  await d.locator('summary').press('Enter');
  await expect(d).not.toHaveAttribute('open');
  await expect(d.locator('[data-box-fact]').first()).toBeHidden();
});
