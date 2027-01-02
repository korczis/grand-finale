// The Academy uses the same localized routes and synthetic scenarios as the rest of the atlas.
// Exercise the index, lesson self-check, reversible language pairing and the lesson's practice:
// every situation a lesson offers plays in place on its own graph path, taken from its own run.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, siteText, sitemapUrls, test } from './fixtures.mjs';

const kase = (id, lang) => JSON.parse(readFileSync(path.join(ROOT, `site/static/gen/cases/${id}.${lang}.json`), 'utf8'));
/** What the visible graph shows: its projection, the nodes marked as taken and the current one. */
const drawn = (page) => page.evaluate(() => {
  const fig = [...document.querySelectorAll('[data-graph]')].find((f) => f.offsetParent);
  const g = fig.querySelector('[data-graph-canvas]').__gf;
  if (!g || !fig.dataset.dir) return null;
  return { src: fig.closest('[data-case-graph]')?.dataset.caseGraph, on: g.cy.nodes('.node.on').map((n) => n.id()).sort(), now: g.cy.nodes('.now').map((n) => n.id()) };
});
const taken = (c, n = 1) => [...new Set(c.steps.slice(0, n).map((s) => s.node))].sort();

for (const [lang, index, first, simulation, counterpart] of [
  ['cs', 'akademie/', 'akademie/plan-predem/', 'simulace/predani-digitalniho-archivu/', 'en/academy/plan-ahead/'],
  ['en', 'en/academy/', 'en/academy/plan-ahead/', 'en/simulate/digital-archive-handover/', 'akademie/plan-predem/'],
]) {
  test(`academy ${lang}: progression and applied lesson`, async ({ page }) => {
    await page.goto(BASE + index);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    const lessonLinks = page.locator('[data-academy-lesson]');
    expect(await lessonLinks.count()).toBeGreaterThan(1);
    await page.locator('[data-academy-start]').click();
    await expect(page).toHaveURL(BASE + first);
    await expect(page.locator('[data-academy-article] h2')).toHaveCount(3);
    for (const heading of await page.locator('[data-academy-article] h2 .zola-anchor').all()) {
      await expect(heading).toHaveCSS('opacity', '1');
      // The heading's own text names its link (WCAG 2.5.3), and it is a 44 px tap target.
      await expect(heading).not.toHaveAttribute('aria-label', /.*/);
      expect((await heading.boundingBox()).height).toBeGreaterThanOrEqual(44);
    }
    // The question: every answer is closed until it is chosen, and opening one closes the other.
    const wrong = page.locator('[data-academy-choice=wrong]');
    const right = page.locator('[data-academy-choice=right]');
    expect(await wrong.count()).toBeGreaterThan(1);
    await expect(right).toHaveCount(1);
    await expect(right.locator('p').first()).toBeHidden();
    await wrong.first().locator('summary').click();
    await expect(wrong.first().locator('p')).toBeVisible();
    await right.locator('summary').focus();
    await page.keyboard.press('Enter');
    await expect(right.locator('p').first()).toBeVisible();
    await expect(wrong.first().locator('p')).toBeHidden();
    await page.locator('[data-academy-next]').click();
    expect(page.url()).not.toBe(BASE + first);
    await page.goto(BASE + first);
    await page.locator('nav[aria-label=Main] [data-lang-switch]').click();
    await expect(page).toHaveURL(BASE + counterpart);
    await page.goto(BASE + first);
    await page.locator('section[aria-labelledby=lesson-connectors] li a').first().click();
    await expect(page.locator('#related-academy')).toBeVisible();
    await page.locator('section[aria-labelledby=related-academy] li a').first().click();
    await expect(page).toHaveURL(BASE + first);
    await page.locator('[data-academy-simulation]').first().click();
    await expect(page).toHaveURL(BASE + simulation);
    await expect(page.locator('#related-academy')).toBeVisible();
    await page.locator('section[aria-labelledby=related-academy] li a').first().click();
    await expect(page).toHaveURL(BASE + first);
    expect(page.consoleErrors).toEqual([]);
  });
}

// One test per lesson, read from the sitemap: the runner's time limit then bounds a lesson.
const lessonPages = (index) => sitemapUrls().filter((u) => u.startsWith(BASE + index) && u !== BASE + index);
for (const [lang, index] of [['cs', 'akademie/'], ['en', 'en/academy/']]) {
  test(`academy ${lang}: the index links every lesson`, async ({ page }) => {
    await page.goto(BASE + index);
    const linked = await page.locator('[data-academy-lesson]').evaluateAll((all) => [...new Set(all.map((a) => a.href))]);
    expect(linked.length).toBeGreaterThan(1);
    expect(linked.sort()).toEqual(lessonPages(index).sort());
  });
  for (const url of lessonPages(index)) {
    test(`academy ${lang}: every situation plays its own run in place: ${url.split('/').at(-2)}`, async ({ page }) => {
      await page.setViewportSize({ width: 1440, height: 1000 });
      await page.goto(url);
      const ids = await page.locator('[data-practice]').evaluateAll((all) => all.map((l) => l.dataset.practice));
      expect(ids.length, url).toBeGreaterThan(0);
      const seen = new Set();
      const simulations = new Set();
      for (const id of ids) {
        const c = kase(id, lang);
        const card = page.locator(`[data-practice="${id}"]`);
        await expect(card).toContainText(c.title);
        await expect(card).toContainText(c.end_label);
        await expect(card).toContainText(c.decided.label);
        await card.locator('[data-academy-play]').click();
        await expect(page.locator('[data-case-title]')).toHaveText(c.title);
        await expect(page.locator('[data-now]')).toHaveText(c.steps[0].label);
        // The panel names the place by a node of this drawing, not by the plan's word for it.
        const drawing = JSON.parse(readFileSync(path.join(ROOT, 'site/static', c.graph), 'utf8'));
        await expect(page.locator('[data-now-node]')).toHaveText(drawing.nodes.find((n) => n.id === c.steps[0].node).kind_name);
        expect(new URL(page.url()).searchParams.get('case')).toBe(id);
        await expect.poll(() => drawn(page), `${url} ${id}`).toEqual({ src: c.graph, on: taken(c), now: [c.steps[0].node] });
        await page.keyboard.press('ArrowRight');
        await expect(page.locator('[data-now]')).toHaveText(c.steps[1].label);
        seen.add(JSON.stringify([c.graph, c.path, c.steps.map((s) => s.label)]));
        simulations.add(await card.locator('[data-academy-simulation]').getAttribute('href'));
      }
      expect(seen.size, `${url}: every situation is its own`).toBe(ids.length);
      expect(simulations.size, `${url}: every full simulation is its own`).toBe(ids.length);
      expect(page.consoleErrors).toEqual([]);
    });
  }
}

// One test per lesson: together they outlast the time limit on a busy runner.
const onTwoPlans = sitemapUrls().filter((u) => u.startsWith(`${BASE}en/academy/`)
  && siteText(`${u.slice(BASE.length)}index.html`).split('data-case-graph=').length > 2);
test('some lessons have situations on two plans', () => { expect(onTwoPlans.length).toBeGreaterThan(0); });
for (const url of onTwoPlans) {
  test(`${url.slice(BASE.length)} shows the graph of the chosen situation, and the browser confirms it`, async ({ page }) => {
    await page.goto(url);
    expect(await page.locator('[data-case-graph]').count()).toBeGreaterThan(1);
    for (const id of await page.locator('[data-practice]').evaluateAll((all) => all.map((l) => l.dataset.practice).reverse())) {
      await page.locator(`[data-practice="${id}"] [data-academy-play]`).click();
      await expect(page.locator('[data-case-title]')).toHaveText(kase(id, 'en').title);
      await expect(page.locator('[data-case-graph]:visible')).toHaveCount(1);
      await expect(page.locator('[data-case-graph]:visible')).toHaveAttribute('data-case-graph', kase(id, 'en').graph);
      await page.locator('[data-run]').click();
      await expect(page.locator('[data-match=true]')).toBeVisible();
      await expect(page.locator('body')).toHaveAttribute('data-sim-digest', kase(id, 'en').trace_digest);
    }
  });
}

test('a full simulation shows the path of its own run before anything is pressed', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  const seen = new Set();
  for (const [url, id] of [['simulace/bezne-potvrzeni/', 'timely-confirmation'], ['simulace/aktivita-neni-potvrzeni/', 'automated-activity'], ['simulace/vypadek-kontaktu/', 'channel-outage']]) {
    await page.goto(BASE + url);
    await page.locator('[data-graph]').scrollIntoViewIfNeeded();
    await expect.poll(async () => (await drawn(page))?.on, url).toEqual(taken(kase(id, 'cs')));
    await expect(page.locator('[data-path-note]')).toBeVisible();
    seen.add(await page.evaluate(() => {
      const { cy } = document.querySelector('[data-graph-canvas]').__gf;
      return cy.nodes('.node').map((n) => n.data('text')).join('|');
    }));
  }
  expect(seen.size, 'three simulations, three drawings').toBe(3);
});

test.describe('a lesson on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  test('plays in place with 44 px controls and no sideways scroll', async ({ page }) => {
    await page.goto(`${BASE}akademie/`);
    await page.goto(await page.locator('[data-academy-lesson]').nth(1).evaluate((a) => a.href));
    await page.locator('[data-academy-play]').last().tap();
    await expect(page.locator('[data-scrubber]')).toBeVisible();
    await expect.poll(async () => (await drawn(page))?.on.length || 0).toBeGreaterThan(0);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    const small = await page.locator('#practice').evaluate((el) => [...el.querySelectorAll('button, a, input')]
      .filter((e) => e.offsetParent !== null).map((e) => [e.textContent.trim().slice(0, 30), e.getBoundingClientRect()])
      .filter(([, r]) => r.height < 44 || r.width < 44).map(([t]) => t));
    expect(small).toEqual([]);
  });
});

// The right answer is the engine's: its step exists in the linked simulation, at the same time and
// under the same name, and the simulation opens on it.
for (const [lang, index] of [['cs', 'akademie/'], ['en', 'en/academy/']]) {
  test(`academy ${lang}: every right answer opens the engine step that decides it`, async ({ page }) => {
    await page.goto(BASE + index);
    const lessons = await page.locator('[data-academy-lesson]').evaluateAll((links) => [...new Set(links.map((a) => a.href))]);
    expect(lessons.length).toBeGreaterThan(1);
    test.setTimeout(20_000 * lessons.length); // the walk grows with the Academy
    for (const lesson of lessons) {
      await page.goto(lesson);
      const right = page.locator('[data-academy-choice=right]');
      await right.locator('summary').click();
      const offset = await right.locator('[data-academy-proof] figcaption span').innerText();
      const label = await right.locator('[data-academy-proof] figcaption strong').innerText();
      // The proof is drawn on the run's timeline chart, and the decisive step is on it.
      const chart = right.locator('[data-academy-proof] [data-timeline-chart]');
      await chart.scrollIntoViewIfNeeded();
      await expect(chart).toHaveAttribute('data-ready', '');
      expect(await chart.evaluate((el) => el.__gfTimeline.events.map((e) => e.label))).toContain(label);
      await right.locator('[data-academy-proof-link]').click();
      await expect(page).toHaveURL(/[?&]step=\d+/);
      // Read in the page: page.url() may still name the page before, until Playwright hears of the move.
      const n = await page.evaluate(() => new URLSearchParams(location.search).get('step'));
      const step = page.locator(`[data-step="${n}"]`);
      await expect(step).toHaveAttribute('aria-current', 'step');
      await expect(step.locator('[data-step-label]')).toHaveText(label);
      await expect(page.locator('[data-when]').filter({ has: step })).toContainText(offset);
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

test.describe('academy on a phone without JavaScript', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, javaScriptEnabled: false });
  test('the complete learning path remains navigable and readable', async ({ page }) => {
    await page.goto(BASE + 'akademie/');
    const links = page.locator('[data-academy-lesson]');
    const count = await links.count();
    expect(count).toBeGreaterThan(1);
    test.setTimeout(20_000 * count); // the walk grows with the Academy
    for (let i = 0; i < count; i++) {
      await page.goto(BASE + 'akademie/');
      await links.nth(i).click();
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
      await expect(page.locator('[data-academy-article]')).toBeVisible();
      for (const choice of await page.locator('[data-academy-choice]').all()) {
        await choice.locator('summary').click();
        await expect(choice.locator('p').first()).toBeVisible();
        // The timeline's labels are unreadable at this width: the step is named in words instead.
        if (await choice.locator('[data-academy-proof]').count()) {
          await expect(choice.locator('[data-academy-proof] figcaption')).toBeVisible();
          await expect(choice.locator('[data-academy-proof] [data-timeline-chart]')).toHaveCount(1);
          await expect(choice.locator('[data-academy-proof] [data-timeline-chart]')).toBeHidden();
        }
      }
      await expect(page.locator('[data-academy-simulation]').first()).toBeVisible();
    }
  });
});

for (const [lang, lesson] of [['cs', 'akademie/zkontroluj-plan/'], ['en', 'en/academy/check-the-plan/']]) {
  test(`academy ${lang}: the lesson on the plan check leads to algorithms that run (I0510)`, async ({ page }) => {
    await page.goto(`${BASE}${lesson}`);
    await expect(page.locator('[data-academy-choice=right]')).toHaveCount(1);
    await page.locator('[data-academy-article] a[href*="#learn"]').click();
    await expect(page.locator('#learn')).toBeInViewport();
    await expect(page.locator('[data-lesson-run]').first().getByRole('button')).toBeVisible();
  });
}
