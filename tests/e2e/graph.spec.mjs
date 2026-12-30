// The graph component (js/gf-graph.js, rule project.graphs-are-responsive): every node graph
// fits its reader's width with no sideways page scroll, reads at full size on a desktop, keeps
// the page's own scrolling, and zooms and pans by two fingers, Ctrl/Cmd + wheel, a mouse drag,
// buttons and keys; nodes never overlap; the text version and the inspector say what the drawing
// says; the engine's trace marks the path it took; a failure is said, never hidden.
import { gzipSync } from 'node:zlib';
import { BASE, expect, linkTo, siteText, sitemapUrls, test, wideInter } from './fixtures.mjs';

const ready = async (page) => {
  await page.locator('[data-graph]').first().scrollIntoViewIfNeeded();
  await expect(page.locator('[data-graph]').first()).toHaveAttribute('data-dir', /RIGHT|DOWN/, { timeout: 15000 });
};
const view = (page) => page.evaluate(() => {
  const g = document.querySelector('[data-graph-canvas]').__gf;
  return { zoom: g.cy.zoom(), pan: g.cy.pan(), dir: g.dir, full: g.full, selected: g.selected && g.selected.id };
});

for (const [w, h] of [[390, 844], [768, 1024], [1440, 900]]) {
  for (const url of ['jak-to-funguje/', 'en/how-it-works/', 'simulace/bezne-potvrzeni/', 'funkce/', 'architektura/model-planu/']) {
    test(`fits ${w}px, no sideways scroll, nodes apart: ${url}`, async ({ page }) => {
      await page.setViewportSize({ width: w, height: h });
      await page.goto(`${BASE}${url}`);
      if (url === 'funkce/') await page.locator(`main a >> ${linkTo('/funkce/', '*=')}`).first().click();
      await ready(page);
      const m = await page.evaluate(() => {
        const fig = document.querySelector('[data-graph]');
        const g = fig.querySelector('[data-graph-canvas]').__gf;
        const boxes = g.cy.nodes('.node').map((n) => n.renderedBoundingBox({ includeLabels: false }));
        const canvas = fig.querySelector('[data-graph-canvas]').getBoundingClientRect();
        return {
          scroll: document.scrollingElement.scrollWidth, inner: innerWidth, zoom: g.cy.zoom(),
          nodes: boxes.length, plan: g.graph.nodes.length, boxes, canvas: { w: canvas.width, h: canvas.height },
          items: fig.querySelectorAll('[data-graph-text] > ol > li').length,
        };
      });
      expect(m.scroll, 'no sideways scroll').toBeLessThanOrEqual(m.inner);
      expect(m.nodes).toBe(m.plan);
      expect(m.items, 'the text version lists every node').toBe(m.plan);
      expect(m.zoom, 'readable').toBeGreaterThanOrEqual(w < 500 ? 0.65 : 0.85);
      for (const b of m.boxes) {
        expect(b.x1, 'inside the canvas').toBeGreaterThanOrEqual(-1);
        expect(b.x2).toBeLessThanOrEqual(m.canvas.w + 1);
      }
      // The words under a node stand beside each other, never on each other.
      const clash = await page.evaluate(() => {
        const words = document.querySelector('[data-graph-canvas]').__gf.cy.nodes('.port').map((n) => [n.data('text'), n.renderedBoundingBox({ includeNodes: false })]);
        return words.flatMap(([a, p], i) => words.slice(i + 1).filter(([, q]) => p.x1 < q.x2 - 2 && q.x1 < p.x2 - 2 && p.y1 < q.y2 - 2 && q.y1 < p.y2 - 2).map(([b]) => `${a} / ${b}`));
      });
      expect(clash, 'outcome words overlap').toEqual([]);
      for (let i = 0; i < m.boxes.length; i++) {
        for (let j = i + 1; j < m.boxes.length; j++) {
          const [a, b] = [m.boxes[i], m.boxes[j]];
          const apart = a.x2 <= b.x1 || b.x2 <= a.x1 || a.y2 <= b.y1 || b.y2 <= a.y1;
          expect(apart, `nodes ${i} and ${j} overlap`).toBe(true);
        }
      }
    });
  }
}

// The trunk's train was refused on Linux for words no Mac showed over each other (#117).
test('an outcome gets the room its words take in a wide font', async ({ page }) => {
  await wideInter(page);
  for (const [url, width] of [['jak-to-funguje/', 390], ['en/how-it-works/', 390], ['en/how-it-works/', 1440], ['architektura/model-planu/', 390], ['funkce/overeni-dukazu/', 1440]]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(BASE + url);
    await ready(page);
    const seen = await page.evaluate(() => {
      const { cy, dir } = document.querySelector('[data-graph-canvas]').__gf;
      const pen = document.createElement('canvas').getContext('2d');
      pen.font = '20px Inter';
      const inter = pen.measureText('handover in plain words').width;
      pen.font = "20px Arial, 'Liberation Sans'";
      const meets = (p, q) => p.x1 < q.x2 - 2 && q.x1 < p.x2 - 2 && p.y1 < q.y2 - 2 && q.y1 < p.y2 - 2;
      const words = cy.nodes('.port').map((n) => ({ text: n.data('text'), x: n.position('x'), box: n.boundingBox({ includeNodes: false }) }));
      const nodes = cy.nodes('.node').map((n) => n.boundingBox({ includeLabels: false }));
      return {
        zoom: cy.zoom(),
        wider: inter / pen.measureText('handover in plain words').width,
        clash: words.flatMap((a, i) => words.slice(i + 1).filter((b) => meets(a.box, b.box)).map((b) => `${a.text} / ${b.text}`)),
        hidden: dir === 'RIGHT' ? words.filter((w) => nodes.some((n) => n.x1 > w.x && meets(w.box, n))).map((w) => w.text) : [],
      };
    });
    expect(seen.wider, 'this machine has no wide font to test with').toBeGreaterThan(1.1);
    expect(seen.zoom, `${url}: readable at ${width} px`).toBeGreaterThanOrEqual(width < 500 ? 0.65 : 0.85);
    expect(seen.clash, `${url}: outcome words overlap`).toEqual([]);
    expect(seen.hidden, `${url}: words under a node`).toEqual([]);
  }
});

for (const list of ['funkce/', 'pravidla/', 'en/features/', 'en/rules/']) {
  test(`left to right, no outcome's words run under a node: every diagram under ${list}`, async ({ page }) => {
    test.setTimeout(120000);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(BASE + list);
    const urls = new Set(await page.locator(`main a >> ${linkTo(BASE + list, '^=')}`).evaluateAll((as) => as.map((a) => a.href.split('#')[0])));
    urls.delete(BASE + list);
    expect(urls.size, list).toBeGreaterThan(5);
    for (const url of urls) {
      await page.goto(url);
      await ready(page);
      const hidden = await page.evaluate(() => {
        const { cy, dir } = document.querySelector('[data-graph-canvas]').__gf;
        if (dir !== 'RIGHT') return [];
        const nodes = cy.nodes('.node').map((n) => n.boundingBox({ includeLabels: false }));
        return cy.nodes('.port').filter((p) => {
          const l = p.boundingBox({ includeNodes: false, includeLabels: true });
          // Its own node ends where the port stands; only the nodes after it can hide the words.
          return nodes.some((n) => n.x1 > p.position('x') && l.x2 - 4 > n.x1 && l.x1 + 4 < n.x2 && l.y2 - 4 > n.y1 && l.y1 + 4 < n.y2);
        }).map((p) => p.data('text'));
      });
      expect(hidden, url).toEqual([]);
    }
  });
}

test('a part of a kind the component has no colour for is drawn like the others', async ({ page, context }) => {
  await context.route('**/gen/graph/feature-regular-challenges.en.json', async (r) => {
    const g = JSON.parse(siteText('gen/graph/feature-regular-challenges.en.json'));
    g.nodes[0].kind = 'novelty';
    await r.fulfill({ contentType: 'application/json', body: JSON.stringify(g) });
  });
  await page.goto(`${BASE}en/features/regular-check-ins/`);
  await ready(page);
  const accents = await page.evaluate(() => {
    const { cy } = document.querySelector('[data-graph-canvas]').__gf;
    return cy.nodes('.node').map((n) => n.style('background-gradient-stop-colors').split(' ').length);
  });
  expect(new Set(accents)).toEqual(new Set([4]));
  expect(page.consoleErrors).toEqual([]);
});

test('the page keeps its wheel; Ctrl + wheel, buttons, keys and a drag zoom and pan', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}jak-to-funguje/`);
  await ready(page);
  const canvas = page.locator('[data-graph-canvas]');
  const box = await canvas.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + 200);
  const before = await view(page);
  await page.mouse.wheel(0, 200);
  await expect(page.locator('[data-graph-hint]')).toBeVisible();
  expect((await view(page)).zoom, 'a plain wheel does not zoom').toBe(before.zoom);
  await expect(page.locator('[data-graph-hint]')).toBeHidden({ timeout: 4000 });
  await canvas.dispatchEvent('wheel', { deltaY: -240, ctrlKey: true, clientX: box.x + 300, clientY: box.y + 200 });
  expect((await view(page)).zoom, 'Ctrl + wheel zooms in').toBeGreaterThan(before.zoom);
  await page.locator('[data-graph-fit]').click();
  const fitted = await view(page);
  await page.locator('[data-graph-in]').click();
  expect((await view(page)).zoom).toBeGreaterThan(fitted.zoom);
  await page.locator('[data-graph-out]').click();
  await page.locator('[data-graph-out]').click();
  expect((await view(page)).zoom).toBeLessThan(fitted.zoom);
  const p0 = (await view(page)).pan;
  const now = await canvas.boundingBox();
  // From the empty right edge: the tools stand in the left corner.
  const from = now.x + now.width - 140;
  await page.mouse.move(from, now.y + 40);
  await page.mouse.down();
  await page.mouse.move(from + 100, now.y + 90, { steps: 4 });
  await page.mouse.up();
  const p1 = (await view(page)).pan;
  expect(Math.round(p1.x - p0.x), 'a mouse drag pans').toBe(100);
  await canvas.focus();
  for (const key of ['+', '=', '-', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'x']) await page.keyboard.press(key);
  await page.keyboard.press('0');
  expect((await view(page)).zoom).toBeCloseTo(fitted.zoom, 5);
});

test('two fingers pinch and pan; one finger is left to the page', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`${BASE}jak-to-funguje/`);
  await ready(page);
  const box = await page.locator('[data-graph-canvas]').boundingBox();
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x: box.x + x, y: box.y + y, id })) });
  const before = await view(page);
  await touch('touchStart', [[100, 100]]);
  await touch('touchMove', [[100, 60]]);
  await touch('touchEnd', []);
  expect((await view(page)).zoom, 'one finger does not zoom').toBe(before.zoom);
  await touch('touchStart', [[120, 120], [200, 120]]);
  await touch('touchMove', [[100, 130], [240, 130]]);
  await touch('touchMove', [[80, 140], [280, 140]]);
  await touch('touchEnd', []);
  const after = await view(page);
  expect(after.zoom, 'a pinch zooms in').toBeGreaterThan(before.zoom);
});

test('full screen frees every gesture, lays out for the screen and closes on Escape', async ({ page }) => {
  await page.setViewportSize({ width: 2560, height: 1300 });
  await page.goto(`${BASE}jak-to-funguje/`);
  await ready(page);
  await page.locator('[data-graph-full]').click();
  await expect(page.locator('[data-graph]')).toHaveAttribute('data-dir', 'RIGHT');
  expect((await view(page)).full).toBe(true);
  await expect(page.locator('[data-graph]')).toHaveAttribute('aria-label', await page.locator('[data-graph] figcaption').textContent());
  const box = await page.locator('[data-graph-canvas]').boundingBox();
  const z = (await view(page)).zoom;
  await page.locator('[data-graph-canvas]').dispatchEvent('wheel', { deltaY: 200, clientX: box.x + 100, clientY: box.y + 100 });
  expect((await view(page)).zoom, 'in full screen a plain wheel zooms').toBeLessThan(z);
  expect(await page.evaluate(() => document.scrollingElement.scrollWidth <= innerWidth)).toBe(true);
  await page.keyboard.press('Escape');
  expect((await view(page)).full).toBe(false);
});

// A quick reader presses Enter before the browser draws the frame that shows what is said about
// the step N chose (I0498): Alpine shows it at the next frame, and the focus still lands on it.
test('Enter right after N, before the next frame, opens what is said about the step', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}en/how-it-works/`);
  await ready(page);
  const fig = page.locator('[data-graph]').first();
  const canvas = fig.locator('[data-graph-canvas]');
  await canvas.focus();
  const { chosen, shown } = await canvas.evaluate((el) => new Promise((done) => {
    el.__gf.select(null, false);
    const key = (k) => el.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }));
    // N chooses a step; Enter comes once Alpine has taken the choice in and before any frame is
    // drawn: microtasks run to their end first.
    requestAnimationFrame(() => {
      key('n');
      queueMicrotask(() => queueMicrotask(() => {
        const about = el.closest('[data-graph]').querySelector('[data-graph-inspector]');
        const shown = about.checkVisibility();
        key('Enter');
        done({ chosen: el.__gf.selected.sub, shown });
      }));
    });
  }));
  expect(shown, 'Enter came before the frame that shows it').toBe(false);
  const inspector = fig.locator('[data-graph-inspector]');
  await expect(inspector).toBeFocused();
  await expect(inspector.locator('h3')).toHaveText(chosen);
});

// A reader without a mouse works on the drawing itself, not only in the text version under it.
for (const [lang, url, about] of [['cs', 'jak-to-funguje/', 'N a P'], ['en', 'en/how-it-works/', 'N and P'], ['en', 'en/architecture/plan-model/', 'N and P']]) {
  test(`the keyboard alone chooses every step and opens what is said about it: ${url}`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(BASE + url);
    await ready(page);
    const fig = page.locator('[data-graph]').first();
    const canvas = fig.locator('[data-graph-canvas]');
    const inspector = fig.locator('[data-graph-inspector]');
    await expect(canvas, lang).toHaveAccessibleDescription(new RegExp(about));
    // The last control above the drawing, then Tab: the drawing takes the focus.
    await fig.locator('[data-graph-full]').focus();
    const keys = fig.locator('[data-graph-keys]');
    await expect(keys).toHaveClass(/(^| )sr-only/);
    await page.keyboard.press('Tab');
    await expect(canvas).toBeFocused();
    // Who sees the page but uses no mouse reads the keys too, and the drawing stays in its place.
    await expect(keys).not.toHaveClass(/sr-only/);
    expect((await keys.boundingBox()).height).toBeGreaterThan(15);
    const at = () => canvas.evaluate((el) => ({ id: el.__gf.selected && el.__gf.selected.id, drawn: el.__gf.cy.$('.node:selected').map((n) => n.id()) }));
    const ids = await canvas.evaluate((el) => { el.__gf.select(null, false); return el.__gf.graph.nodes.map((n) => n.id); });
    expect(ids.length).toBeGreaterThan(2);
    await page.keyboard.press('Enter');
    await expect(canvas, 'nothing is chosen yet, so Enter leads nowhere').toBeFocused();
    for (const id of ids) {
      await page.keyboard.press('n');
      expect(await at()).toEqual({ id, drawn: [id] });
      await page.keyboard.press('Enter');
      await expect(inspector).toBeFocused();
      await expect(inspector).toHaveAccessibleName(lang === 'cs' ? 'O vybraném kroku' : 'About the chosen step');
      await expect(keys).toHaveClass(/(^| )sr-only/);
      const said = await canvas.evaluate((el) => el.__gf.selected.sub);
      await expect(inspector.locator('h3')).toHaveText(said);
      await canvas.focus();
    }
    await page.keyboard.press('n');
    expect((await at()).id, 'after the last step comes the first').toBe(ids[0]);
    await page.keyboard.press('Shift+P');
    expect((await at()).id, 'and before the first the last').toBe(ids.at(-1));
    // With a modifier the key is the browser's: Ctrl and + enlarges the page, not the drawing.
    const left = await canvas.evaluate((el) => {
      const zoom = el.__gf.cy.zoom();
      const taken = ['ctrlKey', 'metaKey', 'altKey'].flatMap((m) => ['+', '-', '0', 'n', 'ArrowLeft'].filter((key) => !el.dispatchEvent(new KeyboardEvent('keydown', { key, [m]: true, cancelable: true }))));
      return { taken, same: el.__gf.cy.zoom() === zoom, id: el.__gf.selected.id };
    });
    expect(left).toEqual({ taken: [], same: true, id: ids.at(-1) });
  });
}

test('in full screen the line with the keys leaves the size the reader chose', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}en/how-it-works/`);
  await ready(page);
  const full = page.locator('[data-graph-full]').first();
  await full.click();
  await expect.poll(async () => (await view(page)).full).toBe(true);
  // A change of the canvas's size starts a new layout within a frame, and each has a number.
  const frames = () => page.evaluate(() => new Promise((done) => { requestAnimationFrame(() => requestAnimationFrame(() => done(document.querySelector('[data-graph-canvas]').__gf.seq))); }));
  // The drawing is laid out for the screen first; the reader's own size comes after that.
  await frames();
  await page.evaluate(async () => { await document.querySelector('[data-graph-canvas]').__gf.draw(); });
  await page.locator('[data-graph-in]').first().click();
  await page.locator('[data-graph-in]').first().click();
  const chosen = await view(page);
  const height = (await page.locator('[data-graph-canvas]').first().boundingBox()).height;
  const layouts = await frames();
  await full.focus();
  await page.keyboard.press('Tab');
  await expect(page.locator('[data-graph-keys]').first()).not.toHaveClass(/sr-only/);
  expect(await frames(), 'no new layout').toBe(layouts);
  expect((await page.locator('[data-graph-canvas]').first().boundingBox()).height).toBe(height);
  expect((await view(page)).zoom).toBeCloseTo(chosen.zoom, 5);
});

test('the text version and the inspector select nodes and follow outcomes', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}en/how-it-works/`);
  await ready(page);
  await page.locator('[data-graph-text] summary').click();
  // The text version and the inspector word each node from its spec in the page's language; the
  // plan's own label (the principal's text) is shown beside it as written.
  await page.locator('[data-graph-text] button', { hasText: 'Time to reply: 7 days to answer' }).click();
  const inspector = page.locator('[data-graph-inspector]');
  await expect(inspector.locator('h3')).toHaveText('7 days to answer');
  await expect(inspector.locator('[data-plan-label]')).toHaveText('7-day answer window');
  await expect(inspector).toContainText('evaluated by the engine');
  await inspector.locator('button', { hasText: 'silence' }).click();
  await expect(inspector.locator('h3')).toHaveText('a policy picks the route');
  await expect(inspector.locator(`a >> ${linkTo('how-it-works/#kind-branch', '$=')}`)).toHaveCount(1);
  // A block body: an evaluate that returns the collection `emit` gives back serialises the
  // whole graph, seconds on a slow runner.
  await page.evaluate(() => { document.querySelector('[data-graph-canvas]').__gf.cy.$id('release').emit('tap'); });
  await expect(inspector).toContainText('simulated effect');
  await page.evaluate(() => { const g = document.querySelector('[data-graph-canvas]').__gf; g.cy.emit('tap'); });
  await expect(inspector).toBeHidden();
  await page.evaluate(() => { document.querySelector('[data-graph-canvas]').__gf.select('no-such-node', false); });
  await expect(inspector).toBeHidden();
});

test('a feature page opens with the part the engine decides selected', async ({ page }) => {
  await page.goto(`${BASE}en/features/`);
  const links = page.locator(`main a >> ${linkTo('/en/features/', '*=')}`);
  for (const href of await links.evaluateAll((as) => as.map((a) => a.href))) {
    await page.goto(href);
    if ((await page.locator('[data-graph]').count()) === 0) continue;
    await ready(page);
    const focus = await page.evaluate(() => document.querySelector('[data-graph]').getAttribute('x-data'));
    if (/, ''\)$/.test(focus)) continue;
    expect((await view(page)).selected).toBeTruthy();
    await expect(page.locator('[data-graph-inspector]').first()).toBeVisible();
    // The player further down moves on; the graph that explains this feature's step stays on it.
    const before = (await view(page)).selected;
    await expect.poll(() => page.evaluate(() => window.Alpine.$data(document.querySelector('[data-cases]')).ready)).toBe(true);
    await page.locator('[data-moment-of]').last().click();
    expect((await view(page)).selected).toBe(before);
    return;
  }
  throw new Error('no feature page focuses a node');
});

test('the engine trace marks the path it took and survives a re-layout', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}jak-to-funguje/`);
  await ready(page);
  await page.locator('[data-run]').click();
  await expect(page.locator('[data-graph]')).toHaveAttribute('data-traced', /\d+/);
  const marked = () => page.evaluate(() => {
    const cy = document.querySelector('[data-graph-canvas]').__gf.cy;
    return { on: cy.edges('.on').length, dim: cy.nodes('.node.dim').length, ports: cy.nodes('.port.on').length };
  });
  const m = await marked();
  expect(m.on).toBeGreaterThan(2);
  expect(m.ports).toBe(m.on);
  await page.setViewportSize({ width: 600, height: 900 });
  await expect(page.locator('[data-graph]')).toHaveAttribute('data-dir', 'DOWN');
  expect((await marked()).on).toBe(m.on);
});

test('a later layout overtakes an earlier one, and the theme restyles the drawing', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${BASE}jak-to-funguje/`);
  await ready(page);
  const dir = await page.evaluate(async () => {
    const g = document.querySelector('[data-graph-canvas]').__gf;
    await Promise.all([g.layout(), g.layout()]);
    return g.dir;
  });
  expect(dir).toMatch(/RIGHT|DOWN/);
  const bg = () => page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.cy.nodes('.node').first().style('background-color'));
  await page.evaluate(() => document.documentElement.classList.remove('dark'));
  const light = await bg();
  await page.evaluate(() => document.documentElement.classList.add('dark'));
  await expect.poll(bg).not.toBe(light);
});

test('a library or a projection that fails to load is said, and the text version stays', async ({ page }) => {
  await page.route('**/vendor/cytoscape.min.js', (r) => r.abort());
  await page.goto(`${BASE}jak-to-funguje/`);
  await page.locator('[data-graph]').scrollIntoViewIfNeeded();
  await expect(page.locator('[data-graph-error]')).toContainText('cytoscape.min.js');
  await expect(page.locator('[data-graph-text] li').first()).toBeAttached();
  await page.unroute('**/vendor/cytoscape.min.js');
  await page.route('**/gen/graph/*.json', (r) => r.fulfill({ status: 404, body: 'gone' }));
  await page.locator('[data-graph-retry]').click();
  await expect(page.locator('[data-graph-error]')).toContainText('HTTP 404');
  // Both are back: the third try draws.
  await page.unroute('**/gen/graph/*.json');
  await page.locator('[data-graph-retry]').click();
  await ready(page);
  await expect(page.locator('[data-graph-error]')).toBeHidden();
});

// I0222: the layout worker failed on a live page and the figure said "drawing" for ever.
for (const [lang, at, again] of [['cs', 'funkce/pravidelne-vyzvy/', 'Zkusit nakreslit znovu'], ['en', 'en/features/regular-check-ins/', 'Try drawing it again']]) {
  test(`a layout worker that does not arrive is said, and the reader can ask again (${lang})`, async ({ page }) => {
    let down = 'refused', cut = 0;
    await page.route('**/vendor/elk-worker.min.js', (r) => {
      if (down === 'refused') return r.fulfill({ status: 503, body: '' });
      if (down !== 'cut') return r.fallback();
      cut += 1;
      return r.abort('connectionrefused');
    });
    await page.goto(BASE + at);
    await page.locator('[data-graph]').first().scrollIntoViewIfNeeded();
    const error = page.locator('[data-graph-error]').first();
    await expect(error).toContainText('elk-worker.min.js: not loaded');
    await expect(page.locator('[data-graph-text] li').first()).toBeAttached();
    const button = error.getByRole('button', { name: again });
    // Now the network itself gives no answer: the second failure is said as well.
    down = 'cut';
    await button.click();
    await expect.poll(() => cut).toBeGreaterThan(0);
    await expect(error).toContainText('elk-worker.min.js: not loaded');
    await expect(button).toBeVisible();
    down = '';
    await button.focus();
    await page.keyboard.press('Enter');
    await ready(page);
    await expect(error).toBeHidden();
    await expect(page.locator('[data-graph-canvas]').first()).toBeFocused();
    expect(await page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.cy.nodes('.node').length)).toBeGreaterThan(3);
  });
}

test('a Czech page draws and lists every node in Czech', async ({ page }) => {
  await page.goto(`${BASE}jak-to-funguje/`);
  await ready(page);
  const texts = await page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.cy.nodes('.node').map((n) => n.data('text')));
  expect(texts).toContain('Plán kontrol\njednou za 14 dní');
  expect(texts).toContain('Čas na odpověď\n7 dní na odpověď');
  for (const t of texts) expect(t, 'no English second line').not.toMatch(/\b(days?|friends?|answer|challenge|policy|Every)\b/);
  await expect(page.locator('[data-graph-text] li').first()).toContainText('Plán kontrol: jednou za 14 dní');
});

// Finding GRAPH-TOUCH-01: Cytoscape held the page still when a finger started on a card, and the
// cards cover most of the drawing.
test.describe('one finger', () => {
  test.use({ viewport: { width: 390, height: 800 }, isMobile: true, hasTouch: true });
  test('scrolls the page from a card too, and a tap still chooses the card', async ({ page }) => {
    await page.goto(`${BASE}jak-to-funguje/`);
    await ready(page);
    await page.locator('[data-graph-canvas]').evaluate((el) => el.scrollIntoView({ block: 'start', behavior: 'instant' }));
    // A card in the part of the drawing that is on screen, clear of the navbar; the drawing is
    // half a phone's height high, with the controls above it.
    const card = () => page.evaluate(() => {
      const el = document.querySelector('[data-graph-canvas]');
      const r = el.getBoundingClientRect();
      const n = el.__gf.cy.nodes('.node').filter((x) => { const y = r.top + x.renderedPosition().y; return y > Math.max(r.top, 120) && y < Math.min(r.bottom, innerHeight - 40); })[0];
      const p = n.renderedPosition();
      return { x: r.left + p.x, y: r.top + p.y, id: n.id() };
    });
    const chosen = () => page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf.selected?.id ?? null);
    const cdp = await page.context().newCDPSession(page);
    const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
    const at = await card();
    const before = await page.evaluate(() => scrollY);
    await touch('touchStart', [{ x: at.x, y: at.y }]);
    for (let i = 1; i <= 16; i++) await touch('touchMove', [{ x: at.x, y: at.y - i * 10 }]);
    await touch('touchEnd', []);
    await expect.poll(() => page.evaluate((y) => scrollY - y, before)).toBeGreaterThan(100);
    expect(await chosen(), 'a swipe chooses nothing').toBeNull();
    // Wait until the fling has settled, so that the tap lands on the card it was aimed at.
    await page.waitForFunction(() => { const y = scrollY; return new Promise((ok) => { setTimeout(() => ok(scrollY === y), 150); }); });
    const to = await card();
    await page.touchscreen.tap(to.x, to.y);
    await expect.poll(chosen).toBe(to.id);
  });
});

// The libraries are the heaviest files of the site, so only a page with a drawing pays for them
// (I0068). The budget is their size as sent, compressed; 607 KiB on 2026-12-18.
const BUDGET_KIB = 640;
test('the graph libraries load only for a drawing, and within their budget', async ({ page }) => {
  const asked = new Set();
  page.on('request', (r) => { if (/\/vendor\/(cytoscape|elk)/.test(r.url())) asked.add(r.url().split('?')[0].slice(BASE.length)); });
  const plain = sitemapUrls().find((url) => !siteText(`${url.slice(BASE.length)}index.html`).includes('data-graph'));
  expect(plain, 'a page without a drawing').toBeTruthy();
  await page.goto(plain);
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  await page.waitForLoadState('networkidle');
  expect([...asked], plain).toEqual([]);
  await page.goto(`${BASE}jak-to-funguje/`);
  await ready(page);
  expect([...asked].sort()).toEqual(['vendor/cytoscape.min.js', 'vendor/elk-api.js', 'vendor/elk-worker.min.js']);
  const sent = [...asked].reduce((sum, rel) => sum + gzipSync(siteText(rel)).length, 0) / 1024;
  expect(sent).toBeLessThan(BUDGET_KIB);
});
