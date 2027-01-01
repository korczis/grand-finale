// What a thing consists of and how its parts connect (rule project.composition-is-one-component,
// I0237, gf/parts/composition.html, gfParts in js/gf-views.js). Every figure of the build is read
// against its own projection: each part once in the tree and once in the table, each connection once
// in each, and the view a reader meets first is the one the Topology trait derived. Then a figure is
// used as a reader uses it, at 390 and 1280 px in the light and the dark scheme: its views, the
// address that keeps the view, the keys, folding, a part shown in the drawing, the part a played step
// is on, the figures that share one switch, and how little height a figure takes.
import fs from 'node:fs';
import { BASE, expect, fileFor, sitemapUrls, test } from './fixtures.mjs';

const LANES = 6;
// The figure of one part of the architecture: 7 parts with their own source files, the drawing first.
const PLAN = 'architektura/model-planu/';
// A played run: the drawing first, its tree and table mark the part the current step is on.
const SIM = 'en/simulate/regular-check-in/';
// A feedback page: its context and the two drawings of one player, which share the key `chart`.
const SHARED = 'zpetna-vazba/vysvetlene-odmitnuti/';
// The height a part may take in the table at 1280 px: a row of one line is 36 px with its border, a
// part with two connections or a long name takes two. The tree gives the part and each of its
// connections a line, 36 px each. Before I0237 the plan model's drawing and its list of parts took
// 1664 px at 1280 px (measured on production, 2026-12-19).
const PX_PER_PART = 60;
const PX_PER_LINE = 40;
const OLD_PLAN_FIGURE = 1664;

const pages = sitemapUrls().filter((u) => fs.readFileSync(fileFor(u), 'utf8').includes('data-composition='));

/** Every figure of the open page, as the build wrote it. */
const census = () => [...document.querySelectorAll('[data-composition]')].map((c) => ({
  id: c.dataset.composition,
  first: c.dataset.first,
  json: c.querySelector('[data-graph-json]').href,
  views: [...c.querySelectorAll('[data-tab]')].map((t) => t.dataset.tab),
  tree: [...c.querySelectorAll('[data-parts-tree] > li')].map((li) => li.dataset.node),
  treeEdges: [...c.querySelectorAll('[data-parts-tree] [data-edge]')].map((e) => e.dataset.edge),
  rows: [...c.querySelectorAll('[data-part-view="table"] tbody > tr')].map((tr) => tr.dataset.node),
  tableEdges: [...c.querySelectorAll('[data-part-view="table"] [data-edge]')].map((e) => e.dataset.edge),
}));

/** The views of a figure a reader can see now. */
const shown = (fig) => fig.locator('[data-part-view]').evaluateAll((all) => all.filter((x) => x.getClientRects().length).map((x) => x.dataset.partView));
const asked = (page, key) => new URL(page.url()).searchParams.get(key);
const sideways = (page) => page.evaluate(() => document.scrollingElement.scrollWidth - innerWidth);
/** Lightness from 0 to 1 of a computed colour, in rgb() or oklch(). */
const lightness = (c) => {
  const ok = c.match(/oklch\(([\d.]+)(%?)/);
  if (ok) return Number(ok[1]) / (ok[2] ? 100 : 1);
  const [r, g, b] = c.match(/[\d.]+/g).map(Number);
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
};

test('the figures of parts stand on the pages that explain something', () => {
  expect(pages.length).toBeGreaterThan(100);
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  for (let lane = 0; lane < LANES; lane += 1) {
    test(`every figure lists each part and each connection of its projection once (${lane + 1} of ${LANES})`, async ({ page }) => {
      test.setTimeout(240000);
      const wrong = [];
      for (const url of pages.filter((_, i) => i % LANES === lane)) {
        await page.goto(url);
        for (const f of await page.evaluate(census)) {
          const g = JSON.parse(fs.readFileSync(fileFor(f.json), 'utf8'));
          const nodes = g.nodes.map((n) => n.id).join();
          const edges = g.edges.map((e) => e.id).sort().join();
          const say = (what) => wrong.push(`${url.replace(BASE, '')} ${f.id}: ${what}`);
          if (f.first !== g.figure.view) say(`opens on ${f.first}, the trait says ${g.figure.view}`);
          if (!f.views.includes(f.first)) say(`opens on ${f.first}, which its switch does not offer`);
          if (f.tree.join() !== nodes) say(`the tree lists ${f.tree.join()}, the projection ${nodes}`);
          if ([...f.treeEdges].sort().join() !== edges) say('the tree does not list each connection once');
          if (!f.views.includes('table')) continue;
          if (f.rows.join() !== nodes) say(`the table lists ${f.rows.join()}, the projection ${nodes}`);
          if ([...f.tableEdges].sort().join() !== edges) say('the table does not list each connection once');
        }
      }
      expect(wrong).toEqual([]);
    });
  }
});

for (const [width, scheme] of [[390, 'light'], [390, 'dark'], [1280, 'light'], [1280, 'dark']]) {
  test(`each view of a figure at ${width} px in the ${scheme} scheme, nothing sideways`, async ({ page }) => {
    test.setTimeout(120000);
    await page.setViewportSize({ width, height: 900 });
    await page.emulateMedia({ colorScheme: scheme });
    for (const url of [PLAN, SIM, 'funkce/duveryhodne-kontakty/', 'konektory/predani/predani-repozitare-nastupci/']) {
      await page.goto(BASE + url);
      expect(await page.evaluate(() => document.documentElement.classList.contains('dark')), url).toBe(scheme === 'dark');
      const fig = page.locator('[data-composition]').first();
      const [first, key] = [await fig.getAttribute('data-first'), await fig.getAttribute('data-key')];
      await fig.scrollIntoViewIfNeeded();
      await expect.poll(() => shown(fig), { message: `${url} opens on its own view` }).toEqual([first]);
      const select = fig.locator('[data-view-select]');
      for (const v of ['tree', 'table', 'graph']) {
        if (width < 768) {
          await expect(select).toBeVisible();
          await select.selectOption(v);
          // The chosen view's name never runs under the select's arrow.
          const room = await select.evaluate((s) => {
            const cs = getComputedStyle(s);
            const pen = document.createElement('canvas').getContext('2d');
            pen.font = `${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
            return { end: parseFloat(cs.paddingInlineEnd), left: s.clientWidth - parseFloat(cs.paddingInlineStart) - parseFloat(cs.paddingInlineEnd) - pen.measureText(s.selectedOptions[0].textContent).width };
          });
          expect(room.end, `${url} ${v}: room for the arrow`).toBeGreaterThanOrEqual(32);
          expect(room.left, `${url} ${v}: the name fits beside the arrow`).toBeGreaterThanOrEqual(0);
        } else {
          await expect(select).toBeHidden();
          await fig.locator(`[data-tab="${v}"]`).click();
          await expect(fig.locator(`[data-tab="${v}"]`)).toHaveAttribute('aria-selected', 'true');
        }
        await expect.poll(() => shown(fig), { message: `${url} ${v}` }).toEqual([v]);
        expect(asked(page, key), `${url}: the address keeps the view`).toBe(v);
        expect(await sideways(page), `${url} ${v}: nothing sideways`).toBeLessThanOrEqual(0);
        if (v === 'graph') continue;
        // The panel follows the scheme: light on light, dark on dark.
        const surface = await fig.locator(`[data-part-view="${v}"] ${v === 'tree' ? '[data-parts-tree]' : '[data-table]'}`).first()
          .evaluate((e) => getComputedStyle(e).backgroundColor);
        if (scheme === 'dark') expect(lightness(surface), `${url} ${v}: ${surface}`).toBeLessThan(0.4);
        else expect(lightness(surface), `${url} ${v}: ${surface}`).toBeGreaterThan(0.85);
      }
    }
  });
}

test('the address keeps a figure\'s view, a view nobody knows leaves it, and Back returns', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const fig = page.locator('[data-composition="part"]');
  await page.goto(`${BASE}${PLAN}?part=tree`);
  await expect.poll(() => shown(fig)).toEqual(['tree']);
  await page.goto(`${BASE}${PLAN}?part=sideways`);
  await expect.poll(() => shown(fig)).toEqual(['graph']);
  await expect.poll(() => asked(page, 'part'), 'the unknown view leaves the address').toBeNull();
  await fig.locator('[data-tab="table"]').click();
  expect(asked(page, 'part')).toBe('table');
  // The view already shown is no new step in the history.
  await fig.locator('[data-tab="table"]').click();
  await page.goBack();
  await expect.poll(() => shown(fig)).toEqual(['graph']);
  await page.goForward();
  await expect.poll(() => shown(fig)).toEqual(['table']);
});

test('a link into a view opens that view, and a connection leads to its part', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const fig = page.locator('[data-composition="part"]');
  await page.goto(`${BASE}${PLAN}#part-tree-validate`);
  await expect.poll(() => shown(fig)).toEqual(['tree']);
  await page.goto(`${BASE}${PLAN}?part=table`);
  await fig.locator('[data-part-view="table"] tr[data-node="plan"] a[href="#part-validate"]').click();
  await expect(page.locator('#part-validate')).toBeInViewport();
  expect(new URL(page.url()).hash).toBe('#part-validate');
  await fig.locator('[data-tab="tree"]').click();
  await fig.locator('[data-parts-tree] li[data-node="plan"] a[href="#part-tree-validate"]').click();
  await expect(page.locator('#part-tree-validate')).toBeInViewport();
});

test('the arrows, Home and End move between a figure\'s tabs, and with a modifier they do not', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(BASE + PLAN);
  const fig = page.locator('[data-composition="part"]');
  const tab = (v) => fig.locator(`[data-tab="${v}"]`);
  await tab('graph').focus();
  for (const [key, view] of [['ArrowRight', 'tree'], ['End', 'table'], ['ArrowRight', 'graph'], ['Home', 'graph'], ['ArrowLeft', 'table'], ['ArrowLeft', 'tree'], ['Shift+ArrowLeft', 'tree'], ['a', 'tree']]) {
    await page.keyboard.press(key);
    await expect(tab(view), key).toBeFocused();
    await expect.poll(() => shown(fig), { message: key }).toEqual([view]);
  }
});

test('a part folds its connections away in the tree and shows them again', async ({ page }) => {
  await page.goto(`${BASE}${PLAN}?part=tree`);
  const part = page.locator('[data-composition="part"] [data-parts-tree] > li[data-node="plan"]');
  const fold = part.locator('[data-fold]');
  await expect(fold).toHaveAttribute('aria-expanded', 'true');
  await expect(part.locator('[data-edge]')).toHaveCount(3);
  await expect(part.locator('[data-edge]').first()).toBeVisible();
  await fold.click();
  await expect(fold).toHaveAttribute('aria-expanded', 'false');
  await expect(part.locator('[data-edge]').first()).toBeHidden();
  await fold.click();
  await expect(part.locator('[data-edge]').first()).toBeVisible();
});

test('a part chosen in the table or the tree is shown chosen in the drawing', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  // Opened on the table, the drawing is not drawn yet: it chooses the part as soon as it is.
  await page.goto(`${BASE}${PLAN}?part=table`);
  const fig = page.locator('[data-composition="part"]');
  const chosen = () => page.evaluate(() => document.querySelector('[data-graph-canvas]').__gf?.selected?.id);
  await fig.locator('[data-part-view="table"] tr[data-node="validate"] [data-locate]').click();
  await expect.poll(() => shown(fig)).toEqual(['graph']);
  expect(asked(page, 'part')).toBe('graph');
  await expect.poll(chosen, { timeout: 15000 }).toBe('validate');
  await expect(fig.locator('[data-graph-inspector]')).toBeVisible();
  // Once it is drawn: the choice moves at once.
  await fig.locator('[data-tab="tree"]').click();
  await fig.locator('[data-parts-tree] li[data-node="digest"] [data-locate]').click();
  await expect.poll(() => shown(fig)).toEqual(['graph']);
  await expect.poll(chosen).toBe('digest');
});

test('a played figure marks in its tree and its table the part the current step is on', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.addInitScript(() => {
    window.gfSteps = [];
    addEventListener('gf:step', (ev) => window.gfSteps.push(ev.detail.node || ''));
  });
  await page.goto(`${BASE}${SIM}?run=tree`);
  const fig = page.locator('[data-composition="run"]');
  await expect.poll(() => shown(fig)).toEqual(['tree']);
  const next = page.getByRole('group', { name: 'Simulation controls' }).getByRole('button', { name: 'Next step' });
  // The tree's mark is the class Alpine adds (`target:bg-brand-softer` is the static mark of an
  // anchor), the table's the row's aria-current.
  const marked = (where) => fig.locator(`${where} [data-node]`).evaluateAll((all) => all.filter((e) => e.classList.contains('bg-brand-softer') || e.getAttribute('aria-current') === 'step').map((e) => e.dataset.node));
  for (let i = 0; i < 3; i += 1) {
    await next.click();
    const node = await page.evaluate(() => window.gfSteps.at(-1));
    await expect.poll(() => marked('[data-parts-tree]'), `step ${i + 2}`).toEqual(node ? [node] : []);
  }
  await fig.locator('[data-tab="table"]').click();
  const node = await page.evaluate(() => window.gfSteps.at(-1));
  await expect.poll(() => marked('[data-part-view="table"]')).toEqual(node ? [node] : []);
});

test('the figures of one player share one switch, and another figure keeps its own', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(BASE + SHARED);
  const charts = page.locator('[data-composition][data-key="chart"]');
  await expect(charts).toHaveCount(2);
  const context = page.locator('[data-composition][data-key="context"]');
  const views = (figs) => figs.evaluateAll((all) => all.map((c) => window.Alpine.$data(c).view));
  const own = await context.getAttribute('data-first');
  const shownChart = charts.filter({ visible: true }).first();
  await shownChart.scrollIntoViewIfNeeded();
  await shownChart.locator('[data-tab="tree"]').click();
  expect(await views(charts)).toEqual(['tree', 'tree']);
  expect(asked(page, 'chart')).toBe('tree');
  expect(await views(context)).toEqual([own]);
});

test('a figure takes little room: at 1280 px a part of its table and a line of its tree each about a line', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  for (const url of [`${PLAN}?part=table`, `${PLAN}?part=tree`, 'en/architecture/threat-model/?part=table', 'funkce/duveryhodne-kontakty/?diagram=table', 'funkce/duveryhodne-kontakty/?diagram=tree']) {
    await page.goto(BASE + url);
    const fig = page.locator('[data-composition]').first();
    const [view] = await shown(fig);
    const panel = fig.locator(`[data-part-view="${view}"]`);
    const height = (await panel.boundingBox()).height;
    if (view === 'table') {
      const parts = await panel.locator('tbody > tr').count();
      const rows = (await panel.locator('tbody').boundingBox()).height;
      expect(rows / parts, `${url}: ${Math.round(rows)} px for ${parts} parts in the table`).toBeLessThanOrEqual(PX_PER_PART);
    } else {
      const lines = await panel.locator('[data-parts-tree] > li, [data-parts-tree] [data-edge]').count();
      expect(height / lines, `${url}: ${Math.round(height)} px for ${lines} lines in the tree`).toBeLessThanOrEqual(PX_PER_LINE);
    }
  }
  // The drawing first: the whole figure takes less than half of what its drawing and list took.
  await page.goto(BASE + PLAN);
  const fig = page.locator('[data-composition="part"]');
  await fig.scrollIntoViewIfNeeded();
  await expect(fig.locator('[data-graph]')).toHaveAttribute('data-dir', /RIGHT|DOWN/, { timeout: 15000 });
  expect((await fig.boundingBox()).height).toBeLessThan(OLD_PLAN_FIGURE / 2);
});
