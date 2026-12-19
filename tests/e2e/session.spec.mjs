// The rider's session, minute by minute (I0181): the page says what the recorded traces say, with
// and without JavaScript; a reader chooses what happens and moves the time; and the engine in the
// browser reaches the recorded digest. Times, recipients and phases come from fixtures/safety/.
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, serveBuild, siteText, test, widerFont } from './fixtures.mjs';

const DIR = path.join(ROOT, 'fixtures/safety/motorcycle-ride');
const CASES = readdirSync(DIR).filter((f) => f.endsWith('.scenario.json')).map((f) => f.replace('.scenario.json', ''));
const trace = (id) => JSON.parse(readFileSync(path.join(DIR, `${id}.trace.json`), 'utf8'));
const FILE = JSON.parse(siteText('sim/session-motorcycle-ride.json'));
const PAGES = [['cs', 'pro-koho/motorkari/', 'Příčina není známá'], ['en', 'en/for/motorcycle-riders/', 'The cause is unknown']];
// What the page must say about itself, in each language (I0181, I0206).
const LIMITS = {
  cs: ['Otevřená stránka v prohlížeči nikoho nesleduje', 'poloha je smyšlená a nikomu nic nepřijde', 'Grand Finale nevolá záchranku', 'otevřená stránka v prohlížeči tě nehlídá'],
  en: ['An open page in a browser follows nobody', 'the position is invented and nobody receives anything', 'Grand Finale calls no rescue service', 'an open page in a browser does not watch over you'],
};
// An e-mail address, a phone number or coordinates exact enough to find somebody.
const PERSONAL = /[\w.+-]+@[\w-]+\.\w+|\+\d{3}[ \d]{8,}|\b\d{1,3}\.\d{4,}\s*[,;]\s*\d{1,3}\.\d{4,}\b/;
const clock = (page) => page.locator('[data-session-clock]');
const phase = (page) => page.locator('[data-session-phase]');
const pick = (page, id) => page.locator(`[data-session-case="${id}"]`).click();

test('the browser is given every recorded case of the ride', () => {
  expect(FILE.cases.map((c) => c.scenario.id).sort()).toEqual([...CASES].sort());
});

for (const [lang, url, cause] of PAGES) {
  test(`without JavaScript the page tells every case (${lang})`, async ({ browser }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    await serveBuild(context);
    const page = await context.newPage();
    await page.goto(BASE + url);
    for (const id of CASES) {
      const story = page.locator(`[data-session-story="${id}"]`);
      await expect(story).toBeVisible();
      const told = await story.locator('[data-session-told]').allTextContents();
      const { alerts } = trace(id);
      expect(told.length, id).toBe(alerts.length);
      // A position is mentioned exactly where the alert carries one, and no cause is ever named.
      expect(told.filter((t) => t.includes('(')).length, id).toBe(alerts.filter((a) => a.location).length);
      for (const [i, a] of alerts.entries()) if (a.event !== 'reminder') expect(told[i].toLowerCase(), id).toContain(a.event === 'incident_candidate' ? cause.toLowerCase().split(' ').slice(-1)[0] : cause.toLowerCase());
      for (const at of new Set(alerts.map((a) => a.raised_at.slice(11, 16)))) await expect(story).toContainText(at);
    }
    const main = page.locator('main');
    for (const said of LIMITS[lang]) await expect(main).toContainText(said);
    expect(await main.innerText()).not.toMatch(PERSONAL);
    await context.close();
  });

  test(`a reader chooses what happens and sees who is told (${lang})`, async ({ page }) => {
    await page.goto(BASE + url);
    // Off the route: the contacts are told, and the position is known.
    await pick(page, 'route-deviation');
    await expect(clock(page)).toHaveText('11:10');
    await expect(phase(page)).toHaveAttribute('data-session-phase', 'attention');
    await expect(page.locator('[data-session-position]')).toHaveAttribute('data-session-position', 'known');
    await expect(page.locator('[data-session-story]:visible')).toHaveCount(1);
    await expect(page.locator('[data-session-story="route-deviation"] [aria-current=step] [data-session-told]')).toHaveCount(2);
    // No position: unknown, and nobody is told.
    await pick(page, 'position-unavailable');
    await expect(phase(page)).toHaveAttribute('data-session-phase', 'paused_unknown');
    await expect(page.locator('[data-session-position]')).toHaveAttribute('data-session-position', 'unknown');
    await expect(page.locator('[data-session-story="position-unavailable"] [data-session-told]')).toHaveCount(0);
    // No check-in: he is reminded first, then the contacts are told.
    await pick(page, 'missed-check-in');
    await expect(clock(page)).toHaveText('12:05');
    await page.locator('[data-session-next]').click();
    await expect(clock(page)).toHaveText('12:10');
    await expect(phase(page)).toHaveAttribute('data-session-phase', 'escalating');
    // The address says which case and which minute, and nothing else.
    expect([...new URL(page.url()).searchParams.keys()].sort()).toEqual(['case', 'minute']);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('every case ends on the page as its recorded trace ends', async ({ page }) => {
  await page.goto(BASE + PAGES[1][1]);
  const scrub = page.locator('[data-session-scrub]');
  for (const id of CASES) {
    await pick(page, id);
    await scrub.fill(await scrub.getAttribute('max'));
    const { now, phase: end } = trace(id);
    await expect(clock(page), id).toHaveText(now.slice(11, 16));
    await expect(phase(page), id).toHaveAttribute('data-session-phase', end);
  }
});

test('the time moves by moments, by a link, by itself and is kept in the address', async ({ page }) => {
  // The page's own clock is held, so that playing moves only as far as the test lets it.
  await page.clock.install();
  await page.goto(BASE + PAGES[1][1]);
  await pick(page, 'late-return');
  await expect(page).toHaveURL(/case=late-return&minute=125/);
  // His last position came at 11:50, so at 12:01 it was no longer recent; the time of return was 12:00.
  for (const at of ['12:01', '12:00']) {
    await page.locator('[data-session-prev]').click();
    await expect(clock(page)).toHaveText(at);
  }
  await page.locator('[data-session-story="late-return"] [data-session-moment="completion.accepted"] a').click();
  await expect(clock(page)).toHaveText('12:08');
  await page.locator('[data-session-next]').click();
  await expect(clock(page)).toHaveText('12:30');
  // Playing from the end starts over and stops at the end; a second press pauses.
  const play = page.locator('[data-session-play]');
  await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 1000);
  await play.click();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await page.clock.runFor(4 * 80);
  await expect(clock(page)).toHaveText('10:04');
  await play.click();
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  await page.locator('[data-session-prev]').click();
  await expect(clock(page)).toHaveText('10:00');
  await page.locator('[data-session-scrub]').fill('147');
  await play.click();
  await page.clock.runFor(10 * 80);
  await expect(clock(page)).toHaveText('12:30');
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  await page.reload();
  await expect(clock(page)).toHaveText('12:30');
  await expect(page.locator('[data-session-case="late-return"]')).toHaveAttribute('aria-pressed', 'true');
  expect(page.consoleErrors).toEqual([]);
});

test('the keyboard chooses a case and moves the time', async ({ page }) => {
  await page.goto(BASE + PAGES[1][1]);
  await page.locator('[data-session-case="lost-connectivity"]').focus();
  await page.keyboard.press('Enter');
  await expect(clock(page)).toHaveText('10:51');
  await page.locator('[data-session-scrub]').focus();
  await page.keyboard.press('ArrowLeft');
  await expect(clock(page)).toHaveText('10:50');
  await expect(page.locator('[data-session-position]')).toHaveAttribute('data-session-position', 'known');
});

test('the engine in the browser reaches every recorded digest, and a difference is said', async ({ page }) => {
  await page.goto(BASE + PAGES[1][1]);
  const result = page.locator('[data-session-result]');
  for (const { scenario, trace_digest: digest } of FILE.cases) {
    await pick(page, scenario.id);
    await page.locator('[data-session-check]').click();
    await expect(result).toHaveAttribute('data-same', 'true');
    await expect(result).toContainText(digest);
  }
  // Another record than the one the engine computes is never called the same.
  await page.route('**/sim/session-motorcycle-ride.json', (route) => route.fulfill({ json: { ...FILE, cases: FILE.cases.map((c) => ({ ...c, trace_digest: 'sha256:0' })) } }));
  await page.locator('[data-session-check]').click();
  await expect(result).toHaveAttribute('data-same', 'false');
  await page.unroute('**/sim/session-motorcycle-ride.json');
  await page.route('**/sim/session-motorcycle-ride.json', (route) => route.fulfill({ status: 503, body: '' }));
  await page.locator('[data-session-check]').click();
  await expect(result).toContainText('HTTP 503');
});

test('the session fits a phone, in a wider font too', async ({ page }) => {
  for (const wide of [false, true]) {
    for (const [, url] of PAGES) {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto(BASE + url);
      if (wide) await widerFont(page);
      await page.locator('#session').scrollIntoViewIfNeeded();
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
      for (const b of await page.locator('#session button:visible').all()) expect((await b.boundingBox()).height).toBeGreaterThanOrEqual(44);
    }
  }
});
