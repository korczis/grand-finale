// A simulation reads as a story (knowledge simulation-design-brief-2026-12-18): the person, the
// situation and the outcome first; a player that steps the engine's trace with the plan graph
// marking the current node; the outcome, the recipients, the deciding rules and what would change
// it; the proof (the command line, the digest, the input) last. Every fact is the build's own.
import { BASE, expect, simulationUrls, siteText, test } from './fixtures.mjs';

const ARCHIVE = `${BASE}simulace/predani-digitalniho-archivu/`;
const state = (page) => page.evaluate(() => {
  const s = document.querySelector('[data-story]')._x_dataStack[0];
  const cy = document.querySelector('[data-graph-canvas]').__gf?.cy;
  return { step: s.step, playing: s.playing, now: cy ? cy.nodes('.now').map((n) => n.id()) : null };
});
const graphReady = async (page) => {
  await page.locator('[data-graph]').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-graph]')).toHaveAttribute('data-dir', /RIGHT|DOWN/, { timeout: 15000 });
};

/** From here the page's clock moves only by runFor: an installed clock also runs on by itself, so a
 * slow machine would play further than the test told it to. */
const hold = async (page) => page.clock.pauseAt((await page.evaluate(() => Date.now())) + 1000);

test('the story comes first: who, what happened, how it ended, and a way straight to it', async ({ page }) => {
  await page.goto(ARCHIVE);
  await expect(page.locator('[data-ribbon]')).toHaveText(/nic se neodesílá/);
  await expect(page.locator('h1')).toHaveCount(1);
  await expect(page.locator('[data-hero] a').first()).toLinkTo(/\/pro-koho\//);
  await expect(page.locator('[data-verdict] [data-state]')).toHaveAttribute('data-state', 'effected');
  await expect(page.locator('[data-verdict]')).toContainText('Plán doběhl až do konce.');
  await page.locator('[data-skip]').click();
  await expect(page).toHaveURL(/#result$/);
  // One offset for the fixed navbar (the root's scroll padding), never doubled by the target.
  await expect.poll(() => page.evaluate(() => Math.round(document.querySelector('#result').getBoundingClientRect().top))).toBeLessThanOrEqual(96);
  await expect(page.locator('[data-outcome="effected"]')).toContainText('Nikdo. Účinek proběhl');
  await expect(page.locator('[data-received]')).toContainText('bratr');
  await expect(page.locator('[data-why] li a').first()).toLinkTo(/\/pravidla\//);
  await expect(page.locator('[data-neighbours] a[rel=prev]')).toLinkTo(/\/simulace\//);
  await expect(page.locator('[data-neighbours] a[rel=next]')).toLinkTo(/\/simulace\//);
});

// One test per page: a slow page is named, and no test grows with the number of scenarios (I0205).
const short = (url) => url.slice(BASE.length);
const html = (url) => siteText(`${short(url)}index.html`);
const scenarioOf = (url) => html(url).match(/data-scenario>([^<]+)</)[1].trim();

test('the simulations show every outcome a run can have', () => {
  const seen = new Set(simulationUrls().map((url) => html(url).match(/data-outcome="([^"]+)"/)[1]));
  expect([...seen].sort()).toEqual(['awaiting', 'effected', 'paused']);
});

for (const url of simulationUrls().filter((u) => !u.includes('/en/'))) {
  test(`an outcome has its own words, a pause says it is a safeguard: ${short(url)}`, async ({ page }) => {
    await page.goto(url);
    const sv = await page.locator('[data-outcome]').getAttribute('data-outcome');
    await expect(page.locator('[data-paused-note]')).toHaveCount(sv === 'paused' ? 1 : 0);
    const counter = page.locator('[data-counter] li a');
    for (const a of await counter.all()) {
      await expect(a.locator('[data-state]')).not.toHaveAttribute('data-state', sv);
    }
  });
}

// A plan that waits for its next cycle has closed one: somebody answered, was reached or stood the
// plan down. Until 2026-12-18 these pages said "Waiting. Nothing has happened yet."
for (const lang of ['cs', 'en']) {
  const mine = simulationUrls().filter((u) => u.includes('/en/') === (lang === 'en'));
  for (const url of mine) {
    test(`a run whose cycle closed says how it closed, in the words of the engine: ${short(url)}`, async ({ page }) => {
      const words = JSON.parse(siteText(`gen/words.${lang}.json`));
      await page.goto(url);
      const scenario = (await page.locator('[data-scenario]').textContent()).trim();
      const { ending, trace } = await page.evaluate(async (src) => {
        const [call, f] = await Promise.all([window.gfEngine(), fetch(src).then((r) => r.json())]);
        return call({ op: 'simulate', plan: f.plan, scenario: f.scenario });
      }, `${BASE}sim/${scenario}.json`);
      await expect(page.locator('[data-verdict]'), url).toContainText(words[`story_${ending}_line`]);
      const outcome = page.locator('[data-outcome]');
      for (const part of ['title', 'line', 'who']) await expect(outcome, url).toContainText(words[`story_${ending}_${part}`]);
      if (trace.cycles.at(-1).closed_at) expect(ending, url).not.toBe('awaiting');
    });
  }

  test(`the simulations end in every way a cycle can close (${lang})`, () => {
    const words = JSON.parse(siteText(`gen/words.${lang}.json`));
    const plain = (t) => t.replace(/<[^>]+>/g, ' ').replaceAll('&#x27;', "'").replaceAll('&quot;', '"').replace(/\s+/g, ' ');
    const pages = mine.map((url) => plain(html(url)));
    for (const ending of ['cancelled', 'confirmed', 'effected', 'notified', 'paused']) {
      expect(pages.some((t) => t.includes(words[`story_${ending}_line`])), ending).toBe(true);
    }
  });
}

test('no card of a run whose cycle closed says that it waits', async ({ page }) => {
  for (const [list, waits] of [['simulace/', 'Čeká'], ['scenare/', 'Čeká'], ['en/simulate/', 'Waiting'], ['en/use-cases/', 'Waiting']]) {
    await page.goto(BASE + list);
    const closed = await page.locator('[data-state=awaiting]').allTextContents();
    expect(closed.length, list).toBeGreaterThan(4);
    for (const label of closed) expect(label, list).not.toContain(waits);
    // Away from the ribbon of a run's own page, an effect still says that it was simulated.
    for (const label of await page.locator('[data-state=effected]').allTextContents()) expect(label, list).toMatch(/simul/i);
  }
});

// A plan whose only effects are safety notices (class A) hands nothing over, so no page about its
// run may say that it did. Which runs these are comes from the plans themselves.
for (const [list, title] of [['simulace', 'Upozorněno'], ['en/simulate', 'People told']]) {
  const run = (url) => {
    const { plan, expect: end } = JSON.parse(siteText(`sim/${scenarioOf(url)}.json`));
    const effects = plan.nodes.filter((n) => n.spec.type === 'action').map((n) => n.spec.effect);
    return { effects, only: end.state === 'effected' && effects.every((e) => e.type === 'safety_notice') };
  };
  const mine = simulationUrls().filter((u) => u.startsWith(`${BASE}${list}/`));

  test(`a plan that only warns people has a page (${list})`, () => {
    expect(mine.filter((url) => run(url).only).length).toBeGreaterThanOrEqual(1);
  });

  for (const url of mine) {
    test(`a run that only warns people says who was told, never that something was handed over: ${short(url)}`, async ({ page }) => {
      const { effects, only } = run(url);
      await page.goto(url);
      const scenario = (await page.locator('[data-scenario]').textContent()).trim();
      const { plan, expect: end } = JSON.parse(siteText(`sim/${scenario}.json`));
      const effects = plan.nodes.filter((n) => n.spec.type === 'action').map((n) => n.spec.effect);
      // How the run ended as the page words it: a duress reply's sealed track can tell people while
      // the person's own plan still awaits the next cycle (ADR 0019).
      const ended = await page.locator('[data-verdict]').getAttribute('data-ended');
      const warns = effects.every((e) => e.type === 'safety_notice');
      if (end.state === 'effected' && warns) expect(ended, url).toBe('notified');
      const only = ended === 'notified';
      if (only) expect(warns, url).toBe(true);
      const verdict = page.locator('[data-verdict] [data-state]');
      if (!only) {
        await expect(verdict, url).not.toContainText(title);
        return;
      }
      await expect(verdict, url).toContainText(title);
      await expect(page.locator('[data-received] li'), url).toHaveCount(1);
      const who = await page.locator('[data-received] li p').last().innerText();
      expect(who.split(', '), url).toHaveLength(effects[0].recipients.length);
      await page.locator('[data-use-case-link]').click();
      const normal = page.locator('#view-decisions [data-row]').first();
      await expect(normal, url).toContainText(list === 'simulace' ? 'upozornění (simulace)' : 'notice (simulated)');
      await expect(page.locator('[data-legal-shows]'), url).toContainText(who);
    });
  }
}

test('the proof is last: the command line, the digest and the input the browser ran', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/digital-archive-handover/`);
  const scenario = (await page.locator('[data-scenario]').textContent()).trim();
  await expect(page.locator('[data-cli]')).toHaveText(`grand-finale simulate fixtures/scenarios/${scenario}.scenario.json --json`);
  const tech = page.locator('[data-verify] > [data-engineers]');
  await expect(tech).not.toHaveAttribute('open', '');
  await tech.locator('summary').click();
  const input = await page.locator('[data-input]').evaluate((a) => a.href);
  expect(JSON.parse(siteText(input.slice(BASE.length))).expect.trace_digest).toBe((await page.locator('[data-expected-digest]').textContent()).trim());
});

test('play steps through the trace, the graph marks each step and the engine path', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.clock.install();
  await page.goto(ARCHIVE);
  await graphReady(page);
  await hold(page);
  await page.evaluate(() => scrollTo(0, 0));
  await page.locator('[data-play]').click();
  await expect(page.locator('[data-graph]')).toHaveAttribute('data-traced', /\d+/);
  const nodes = await page.evaluate(() => JSON.parse(document.querySelector('[data-story]').getAttribute('x-data').match(/(\[.*?\])/)[1]));
  await page.clock.runFor(1600);
  let s = await state(page);
  expect(s).toMatchObject({ step: 2, playing: true });
  if (nodes[1]) expect(s.now).toEqual([nodes[1]]);
  await expect.poll(() => page.evaluate(() => document.querySelector('#player').getBoundingClientRect().top), { message: 'play brings the player up' }).toBeLessThan(140);
  await page.locator('[data-play-small]').click();
  expect((await state(page)).playing).toBe(false);
  const total = nodes.length;
  await page.evaluate((n) => document.querySelector('[data-story]')._x_dataStack[0].go(n), total - 1);
  await page.locator('[data-play-small]').click();
  await page.clock.runFor(1600);
  expect(await state(page)).toMatchObject({ step: total, playing: true });
  await page.clock.runFor(1600);
  expect((await state(page)).playing, 'stops at the end').toBe(false);
  await page.locator('[data-play-small]').click();
  expect((await state(page)).step, 'plays again from the start').toBe(1);
  await page.locator('[data-play-small]').click();
});

test('keys, the slider and the record move the step; typing and the graph keep their keys', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${ARCHIVE}?step=3#s3`);
  await graphReady(page);
  await page.locator('h1').click();
  await page.keyboard.press('ArrowRight');
  expect((await state(page)).step).toBe(4);
  await page.keyboard.press('ArrowLeft');
  expect((await state(page)).step).toBe(3);
  await page.keyboard.press('Space');
  expect((await state(page)).playing).toBe(true);
  await page.keyboard.press('Space');
  expect((await state(page)).playing).toBe(false);
  await page.keyboard.press('Control+ArrowRight');
  await page.keyboard.press('x');
  expect((await state(page)).step).toBe(3);
  await page.locator('[data-run]').focus();
  await page.keyboard.press('ArrowRight');
  await page.evaluate(() => document.querySelector('[data-run]').dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true })));
  expect(await state(page), 'a player out of sight keeps still').toMatchObject({ step: 3, playing: false });
  await page.locator('h1').click();
  await page.keyboard.press('ArrowRight');
  expect((await state(page)).step).toBe(4);
  await page.locator('[data-graph-canvas]').focus();
  await page.keyboard.press('ArrowRight');
  await page.locator('[data-scrub]').focus();
  await page.keyboard.press('ArrowRight');
  expect((await state(page)).step, 'the slider moves by itself, the page handler stays out').toBe(5);
  await page.locator('[data-scrub]').fill('7');
  expect((await state(page)).step).toBe(7);
  await page.locator('[data-when="1"] > a').click();
  expect((await state(page)).step, 'a moment opens on its first step').toBe(1);
  await page.locator('#s2 a').first().click();
  expect((await state(page)).step).toBe(2);
  await expect(page).toHaveURL(/\?step=2#s2$/);
});

test('a deep link opens the player on its step, and stepping keeps the player in view', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`${BASE}en/simulate/digital-archive-handover/?step=5#s5`);
  await graphReady(page);
  expect((await state(page)).step).toBe(5);
  const nodes = await page.evaluate(() => JSON.parse(document.querySelector('[data-story]').getAttribute('x-data').match(/(\[.*?\])/)[1]));
  await expect.poll(async () => (await state(page)).now).toEqual(nodes[4] ? [nodes[4]] : []);
  const h = await page.evaluate(() => document.querySelector('[data-graph-canvas]').clientHeight);
  expect(h, 'about half the phone screen').toBeLessThanOrEqual(430);
  await page.evaluate(() => scrollTo(0, document.body.scrollHeight));
  await page.evaluate(() => document.querySelector('[data-story]')._x_dataStack[0].go(6));
  await expect.poll(() => page.evaluate(() => document.querySelector('#player').getBoundingClientRect().top)).toBeLessThan(200);
  await page.evaluate(() => document.querySelector('[data-story]')._x_dataStack[0].go(7));
  expect(await page.evaluate(() => document.scrollingElement.scrollWidth <= innerWidth)).toBe(true);
});

test('the graph keeps a step or a trace that comes before it is drawn, and clears an empty step', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(ARCHIVE);
  await page.evaluate(() => {
    const t = { cycles: [{ path: [{ node: 'schedule', outcome: 'due' }, { node: 'challenge', outcome: 'issued' }] }] };
    window.dispatchEvent(new CustomEvent('gf:trace', { detail: t }));
    window.dispatchEvent(new CustomEvent('gf:step', { detail: { n: 2, node: 'challenge' } }));
  });
  await graphReady(page);
  expect((await state(page)).now).toEqual(['challenge']);
  await expect(page.locator('[data-graph]')).toHaveAttribute('data-traced', '2');
  await page.evaluate(() => window.dispatchEvent(new CustomEvent('gf:step', { detail: { n: 1, node: '' } })));
  expect((await state(page)).now).toEqual([]);
  await page.evaluate(() => {
    const g = document.querySelector('[data-graph-canvas]').__gf;
    g.cy.zoom(2);
    g.cy.pan({ x: 5000, y: 5000 });
    g.mark('release');
  });
  await expect.poll(() => page.evaluate(() => {
    const g = document.querySelector('[data-graph-canvas]').__gf;
    const b = g.cy.$id('release').renderedBoundingBox();
    return b.x1 >= 0 && b.y1 >= 0 && b.x2 <= g.cy.width() && b.y2 <= g.cy.height();
  })).toBe(true);
});

test('both ways and at three speeds: a node in the graph moves to its step', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.clock.install();
  await page.goto(ARCHIVE);
  await graphReady(page);
  await hold(page);
  const nodes = await page.evaluate(() => JSON.parse(document.querySelector('[data-story]').getAttribute('x-data').match(/(\[.*?\])/)[1]));
  const target = nodes[2];
  await page.locator('[data-parts-tree] [data-locate]').first().waitFor({ state: 'attached' });
  await page.evaluate((id) => document.querySelector('[data-graph-canvas]').__gf.pick(id, false), target);
  expect((await state(page)).step, 'the first step on the node').toBe(nodes.indexOf(target) + 1);
  await page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.pick('no-such-node', false));
  expect((await state(page)).step, 'a node the trace never reached moves nothing').toBe(nodes.indexOf(target) + 1);
  const repeated = nodes.find((x, i) => nodes.indexOf(x) !== i);
  if (repeated) {
    const first = nodes.indexOf(repeated) + 1;
    await page.evaluate((n) => document.querySelector('[data-story]')._x_dataStack[0].go(n), first);
    await page.evaluate((id) => document.querySelector('[data-graph-canvas]').__gf.pick(id, false), repeated);
    expect((await state(page)).step, 'the next step on the same node').toBe(nodes.indexOf(repeated, first) + 1);
    await page.evaluate((n) => document.querySelector('[data-story]')._x_dataStack[0].go(n), nodes.length);
    await page.evaluate((id) => document.querySelector('[data-graph-canvas]').__gf.pick(id, false), nodes[0]);
    expect((await state(page)).step, 'wraps to the start').toBe(1);
  }
  const speed = page.locator('[data-speed]');
  await expect(speed).toHaveText('1×');
  await speed.click();
  await expect(speed).toHaveText('2×');
  await page.locator('[data-play-small]').click();
  await page.clock.runFor(800);
  expect((await state(page)).step, 'twice as fast').toBe(2);
  await speed.click();
  await expect(speed).toHaveText('4×');
  await page.clock.runFor(400);
  expect((await state(page)).step, 'four times as fast, still playing').toBe(3);
  await speed.click();
  await expect(speed).toHaveText('1×');
  await page.locator('[data-play-small]').click();
  expect((await state(page)).playing).toBe(false);
});
