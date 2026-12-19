// The dense cards of the home page (rule project.home-cards-are-dense). The owner on 2026-12-19:
// "rozvin kazdou kartu - vice informaci, prite mi to moc vzdusny/roztahany, malo dense, maalo
// interaktivni, amoo realtime". Each story card says the shape of its run before anyone opens it,
// and every number it shows is checked against the scenario page it comes from, never typed here.
// The outcome filter keeps its state in the address, the steps "from check-in to decision" drive
// the timeline chart, and the live band counts the build's age and notices a newer deploy.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, LIVE, ROOT, expect, fileFor, test } from './fixtures.mjs';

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
const shown = (locator) => locator.evaluateAll((all) => all.filter((e) => e.getClientRects().length).length);

for (const [locale, home] of HOMES) {
  test(`every story card on the ${locale} home page tells its run, as its scenario page has it`, async ({ page }) => {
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
      const marks = card.locator('[data-run-strip] a[href*="view=flow"]');
      await expect(marks, `${persona}: one mark per step`).toHaveCount(number(facts.steps));
      runs.push({ persona, facts, flow: await marks.first().getAttribute('href') });
    }
    // Each card against the page its marks lead to: as many steps, as many distinct rules.
    for (const { persona, facts, flow } of runs) {
      const target = new URL(flow, BASE + home);
      expect(target.href.startsWith(BASE), `${persona} stays on the site`).toBe(true);
      await page.goto(target.href);
      const steps = page.locator('[data-timeline] [data-step]');
      await expect(steps, `${persona}: the scenario has the steps its card counts`).toHaveCount(number(facts.steps));
      const rules = await steps.evaluateAll((all) => new Set(all.map((s) => s.dataset.rule).filter(Boolean)).size);
      expect(rules, `${persona}: the scenario has the rules its card counts`).toBe(number(facts.rules));
      await expect(page.locator('main'), `${persona}: the span is the scenario's`).toContainText(facts.span);
    }
    expect(page.consoleErrors).toEqual([]);
  });

  test(`a mark of a story card on the ${locale} home page opens that step of the flow`, async ({ page }) => {
    await page.goto(BASE + home);
    const card = page.locator('[data-persona]').nth(1);
    const marks = card.locator('[data-run-strip] a[href*="view=flow"]');
    const last = (await marks.count()) - 1;
    const href = await marks.nth(last).getAttribute('href');
    await marks.nth(last).click();
    await expect(page).toHaveURL(new URL(href, BASE + home).href);
    const step = new URL(href, BASE).searchParams.get('step');
    if (step) await expect(page.locator(`[data-timeline] [data-step="${step}"]`)).toHaveAttribute('aria-current', 'step');
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the outcome filter on the ${locale} home page splits the stories and keeps its state in the address`, async ({ page }) => {
    await page.goto(BASE + home);
    const cards = page.locator('[data-persona]');
    const buttons = page.locator('[data-outcome-filter] button[data-outcome]');
    const outcomes = (await buttons.evaluateAll((all) => all.map((b) => b.dataset.outcome))).filter((o) => o && o !== 'all');
    expect(outcomes.length, 'at least two outcomes to choose from').toBeGreaterThanOrEqual(2);
    let seen = 0;
    for (const outcome of outcomes) {
      await page.locator(`[data-outcome-filter] button[data-outcome="${outcome}"]`).click();
      await expect(page.locator(`[data-outcome-filter] button[data-outcome="${outcome}"]`)).toHaveAttribute('aria-pressed', 'true');
      await expect.poll(() => page.url(), outcome).toContain(encodeURIComponent(outcome));
      const visible = await shown(cards);
      expect(visible, `${outcome} keeps some stories`).toBeGreaterThan(0);
      expect(visible, `${outcome} hides some stories`).toBeLessThan(AUDIENCES);
      // The address alone brings the same choice back.
      await page.reload();
      await expect.poll(() => shown(cards), `${outcome} after a reload`).toBe(visible);
      seen += visible;
    }
    expect(seen, 'every story has exactly one outcome').toBe(AUDIENCES);
    // Back to every story, and the address forgets the choice.
    const all = page.locator('[data-outcome-filter] button[data-outcome=""], [data-outcome-filter] button[data-outcome="all"]');
    await all.click();
    await expect.poll(() => shown(cards)).toBe(AUDIENCES);
    expect(new URL(page.url()).search).not.toContain(encodeURIComponent(outcomes[0]));
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the steps from check-in to decision on the ${locale} home page drive the timeline chart`, async ({ page }) => {
    await page.goto(BASE + home);
    const steps = page.locator('[data-how-steps] li[data-step-n]');
    expect(await steps.count()).toBeGreaterThanOrEqual(2);
    for (const i of [1, 0]) {
      const step = steps.nth(i);
      const n = await step.getAttribute('data-step-n');
      await step.locator('a, button').first().click();
      await expect(step, `step ${n} is the current one`).toHaveAttribute('aria-current', 'step');
      await expect(page.locator('[data-how-steps] li[aria-current="step"]'), 'one current step').toHaveCount(1);
    }
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the live band on the ${locale} home page counts the build's age and notices a newer deploy`, async ({ page }) => {
    await page.clock.install();
    // Production answers with its own build until the test says it was deployed again.
    let deployed = false;
    await page.route(`${BASE}build.json*`, async (route) => {
      const url = route.request().url();
      const body = LIVE ? await (await route.fetch()).json() : JSON.parse(fs.readFileSync(fileFor(url), 'utf8'));
      return route.fulfill({ json: deployed ? { ...body, commit: 'f'.repeat(40) } : body });
    });
    await page.goto(BASE + home);
    const ago = page.locator('[data-live] [data-live-ago]');
    const newer = page.locator('[data-live] [data-live-newer]');
    await expect(ago).toBeVisible();
    await expect(newer).toBeHidden();
    const before = await ago.textContent();
    await page.clock.fastForward('02:00:00');
    await expect.poll(() => ago.textContent(), 'the age is counted live').not.toBe(before);
    deployed = true;
    await page.clock.fastForward('00:30:00');
    await expect(newer, 'a newer deploy is noticed').toBeVisible();
    expect(page.consoleErrors).toEqual([]);
  });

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
