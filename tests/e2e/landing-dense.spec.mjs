// The dense cards of the home page (rule project.landing-is-dense-and-live), the half that
// tests/e2e/landing-live.spec.mjs leaves out: what a card and a section card count is compared
// with the page it comes from, and the cards stay under a height bound. The owner on 2026-12-19:
// "rozvin kazdou kartu - vice informaci, prite mi to moc vzdusny/roztahany, malo dense, maalo
// interaktivni, amoo realtime". Each story card says the shape of its run before anyone opens it,
// and every number it shows is checked against the scenario page it comes from, never typed here.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, expect, test } from './fixtures.mjs';

const AUDIENCES = fs.readFileSync(path.join(ROOT, 'registry/audiences.toml'), 'utf8').match(/^\[\[audience\]\]$/gm).length;

// How tall a story card and the whole section of stories may be, in CSS pixels. Measured on
// production at 974ff4f6 before the dense cards: a card of the grid was 645 px tall at 1440 px
// and the section 4381 px; at 390 px the section was 10507 px. A dense card says more in less.
const BOUND = {
  390: { card: 760, section: 8400 },
  1440: { card: 560, section: 3500 },
};

const HOMES = [['cs', ''], ['en', 'en/']];
const number = (value) => Number.parseInt(value ?? '', 10);

for (const [locale, home] of HOMES) {
  test(`every story card on the ${locale} home page tells its run, as its scenario page has it`, async ({ page }) => {
    // It opens the home page and then every story's scenario page, so its time grows with them:
    // the 30 s of one page ran out at 38.8 s on a hosted runner (run 50454724415).
    test.setTimeout(30_000 + AUDIENCES * 5_000);
    await page.goto(BASE + home);
    const cards = page.locator('[data-persona]');
    await expect(cards).toHaveCount(AUDIENCES);
    const runs = [];
    for (const card of await cards.all()) {
      const persona = await card.getAttribute('data-persona');
      const run = card.locator('[data-run]');
      await expect(run, persona).toHaveCount(1);
      const facts = {};
      for (const key of ['steps', 'span', 'cycles', 'rules']) {
        facts[key] = await run.getAttribute(`data-run-${key}`);
        expect(facts[key], `${persona} names its ${key}`).toBeTruthy();
        // The fact stands on the card for a reader, not only in an attribute.
        if (key !== 'span') expect(number(facts[key]), `${persona} ${key}`).toBeGreaterThanOrEqual(key === 'cycles' ? 0 : 1);
      }
      await expect(run, `${persona} shows its span`).toContainText(facts.span);
      // The strip has one mark per step, each a link to its own step of the run's flow.
      const marks = card.locator('[data-run-strip] a');
      await expect(marks, `${persona}: one mark per step`).toHaveCount(number(facts.steps));
      const flow = await marks.last().getAttribute('href');
      expect(flow, persona).toMatch(new RegExp(`view=flow&step=${facts.steps}#s${facts.steps}$`));
      runs.push({ persona, facts, flow });
    }
    // Each card against the page its marks lead to: as many steps, as many distinct rules.
    for (const { persona, facts, flow } of runs) {
      const target = new URL(flow, BASE + home);
      expect(target.href.startsWith(BASE), `${persona} stays on the site`).toBe(true);
      await page.goto(target.href);
      const steps = page.locator('#view-flow [data-timeline] [data-step]');
      await expect(steps, `${persona}: the scenario has the steps its card counts`).toHaveCount(number(facts.steps));
      const rules = await steps.evaluateAll((all) => new Set(all.map((s) => s.dataset.rule).filter(Boolean)).size);
      expect(rules, `${persona}: the scenario has the rules its card counts`).toBe(number(facts.rules));
      await expect(page.locator('main'), `${persona}: the span is the scenario's`).toContainText(facts.span);
    }
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the run of a story card on the ${locale} home page names a step on hover and opens the flow on it`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(BASE + home);
    const card = page.locator('[data-persona]').filter({ visible: true }).nth(1);
    const marks = card.locator('[data-run-strip] a');
    const href = await marks.last().getAttribute('href');
    await marks.last().hover();
    await expect(card.locator('[data-run]')).toContainText(await marks.last().getAttribute('aria-label'));
    const steps = await marks.count();
    await marks.last().click();
    await expect(page).toHaveURL(new URL(href, BASE + home).href);
    await expect(page.locator('#view-flow [data-timeline] [data-step]')).toHaveCount(steps);
    await expect(page.locator('#view-flow [data-timeline] [aria-current=step]').first()).toBeVisible();
    expect(await page.locator('[data-scenario-views]').evaluate((el) => window.Alpine.$data(el.parentElement).step)).toBe(steps);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`every section card on the ${locale} home page counts the entries its page lists`, async ({ page }) => {
    await page.goto(BASE + home);
    const counted = page.locator('[data-card-count]');
    expect(await counted.count(), 'section cards that count').toBeGreaterThanOrEqual(3);
    const sections = await counted.evaluateAll((all) => all.map((c) => ({
      count: c.dataset.cardCount || c.textContent.trim(),
      text: c.textContent,
      href: (c.closest('a') || c.querySelector('a') || c.parentElement.closest('li, article, div')?.querySelector('a'))?.href,
    })));
    for (const { count, text, href } of sections) {
      expect(href, `the card counting ${count} leads to its page`).toBeTruthy();
      expect(text, `the card of ${href} shows its count`).toContain(count);
      await page.goto(href);
      // The page lists each of its entries once: as links to pages one level below it or, on a
      // page that holds its entries itself (the FAQ), as links to their own anchors.
      const below = await page.locator('main a[href]').evaluateAll((all, at) => {
        const pages = new Set();
        const anchors = new Set();
        for (const a of all) {
          const [h, hash] = a.href.split('#');
          const bare = h.split('?')[0];
          if (bare.startsWith(at) && bare !== at && !bare.slice(at.length).replace(/\/$/, '').includes('/')) pages.add(bare);
          if (bare === at && hash && document.getElementById(hash)?.contains(a)) anchors.add(hash);
        }
        return pages.size || anchors.size;
      }, href.split(/[?#]/)[0]);
      expect(below, `${href} lists as many entries as its card counts`).toBe(number(count));
    }
    expect(page.consoleErrors).toEqual([]);
  });

  test(`a story card on the ${locale} home page opens more of its story in place`, async ({ page }) => {
    await page.goto(BASE + home);
    const card = page.locator('[data-persona]').filter({ visible: true }).filter({ has: page.locator('[data-story-more]') }).first();
    const more = card.locator('[data-story-more]');
    await expect(more).toHaveCount(1);
    const before = (await card.boundingBox()).height;
    await more.click();
    await expect.poll(async () => (await card.boundingBox()).height, 'the card grows to show more').toBeGreaterThan(before);
    expect(page.consoleErrors).toEqual([]);
  });

  for (const width of [390, 1280]) {
    test(`every fact of a run on the ${locale} home page fits its cell at ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(BASE + home);
      const cells = page.locator('[data-run]:visible dl > div');
      expect(await cells.count()).toBeGreaterThanOrEqual(AUDIENCES * 4);
      const wider = () => cells.evaluateAll((all) => all.filter((c) => c.scrollWidth > c.clientWidth || c.closest('dl').scrollWidth > c.closest('dl').clientWidth)
        .map((c) => c.textContent));
      expect(await wider(), 'facts wider than their cell').toEqual([]);
      // A reader without the site's font gets a wider one, as the hosted runner does.
      await page.evaluate(() => document.documentElement.style.setProperty('--font-sans', "Verdana, 'DejaVu Sans', sans-serif"));
      expect(await wider(), 'facts wider than their cell in a wide font').toEqual([]);
    });
  }

  for (const width of [390, 1440]) {
    test(`the story cards on the ${locale} home page are dense at ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(BASE + home);
      const cards = page.locator('[data-personas] [data-persona]');
      for (const card of await cards.all()) {
        const box = await card.boundingBox();
        expect(box.height, `${await card.getAttribute('data-persona')} at ${width} px`).toBeLessThanOrEqual(BOUND[width].card);
      }
      const section = await page.locator('#stories').boundingBox();
      expect(section.height, `the stories at ${width} px`).toBeLessThanOrEqual(BOUND[width].section);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
      expect(page.consoleErrors).toEqual([]);
    });
  }
}
