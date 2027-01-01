// Finding things (issue I0198, registry/navigation.toml, xtask/src/nav.rs): the sidebar's areas and
// task groups, the finder, the catalogue tree, its filters and comparison, the links from a
// feature or a connector to the simulation step that shows it, and the way back. Ids, routes and
// step numbers are read from the derived files, never typed per page.
import { BASE, expect, hrefsIn, linkTo, readAhead, siteText, sitemapUrls, test } from './fixtures.mjs';

const json = (file) => JSON.parse(siteText(file));
const LANGS = ['cs', 'en'];
const relations = json('gen/nav/relations.json').relations;
const inventory = json('data/connectors.json').connectors;
const bar = Object.fromEntries(LANGS.map((l) => [l, json(`gen/nav/sidebar.${l}.json`)]));
const items = (l) => bar[l].flatMap((a) => a.items);
const leaves = (l, key) => items(l).find((i) => i.key === key).groups.flatMap((g) => g.items);
const listed = new Set(sitemapUrls());
const DET = `${BASE}konektory/detekce/`;
const REL = `${BASE}konektory/predani/`;
const menu = (page, facet) => page.locator(`[data-facet-open="${facet}"]`);
const pickValue = async (page, facet, value) => {
  await menu(page, facet).click();
  await page.locator(`[data-facet="${facet}"] input[value="${value}"]`).check();
  await page.keyboard.press('Escape');
};
const count = (page) => page.locator('[data-atlas-count]');
const focused = (page) => page.evaluate(() => document.activeElement.textContent.trim());

// ---- the derived data ---------------------------------------------------------------------------

test('the sidebar holds every feature and connector once, in both languages, at listed pages', () => {
  for (const l of LANGS) {
    expect(leaves(l, 'features').length).toBe(new Set(relations.filter((r) => r.from.startsWith('feature:')).map((r) => r.from)).size);
    for (const [key, family] of [['connectors_detection', 'detection'], ['connectors_release', 'release']]) {
      const want = inventory.filter((c) => c.family === family).map((c) => c.url[l]).sort();
      expect(leaves(l, key).map((x) => BASE + x.path).sort()).toEqual(want);
    }
    for (const i of items(l)) {
      const paths = [i, ...(i.groups || []).flatMap((g) => [g, ...g.items]), ...(i.children || [])].map((x) => x.path);
      for (const p of paths.filter(Boolean)) expect(listed.has(BASE + p.split('#')[0]), p).toBe(true);
    }
  }
  expect(bar.cs.map((a) => a.items.map((i) => i.key))).toEqual(bar.en.map((a) => a.items.map((i) => i.key)));
});

test('every link to a step names a step the engine recorded, and says what the run covers', () => {
  expect(relations.length).toBeGreaterThan(100);
  const runs = {};
  for (const r of relations) {
    const id = r.source.fixture.split('/').pop().replace('.scenario.json', '');
    runs[id] ??= json(`gen/cases/${id}.en.json`);
    expect(r.step, `${r.from} -> ${r.to}`).toBeLessThanOrEqual(runs[id].steps.length);
    expect(r.step).toBeGreaterThan(0);
    expect(['direct', 'explains', 'intended']).toContain(r.coverage);
  }
  const statuses = new Map(inventory.map((c) => [`connector:${c.id}`, c.status]));
  for (const r of relations.filter((x) => statuses.has(x.from))) {
    expect(r.coverage === 'intended', `${r.from} -> ${r.to}`).toBe(statuses.get(r.from) !== 'simulated');
  }
});

test('every feature and rule page draws its own diagram, and no two draw the same one', async ({ page }) => {
  // Every feature, rule, connector and guide page: its first drawing is of that page alone.
  const own = /gen\/graph\/(feature|rule|connector|guide)-/;
  const file = (u) => `${u.slice(BASE.length)}index.html`;
  const drawn = (u) => siteText(file(u)).match(/gfGraph\('([^']+)'/)[1];
  const pages = [...listed].filter((u) => own.test(siteText(file(u))));
  await readAhead(pages.map(drawn));
  const count = (k) => pages.filter((u) => siteText(file(u)).includes(`gen/graph/${k}-`)).length;
  expect([count('feature'), count('rule'), count('connector'), count('guide')].map((n) => n % 2)).toEqual([0, 0, 0, 0]);
  expect(count('connector')).toBe(2 * json('data/connectors.json').connectors.length);
  const seen = new Map();
  for (const url of pages) {
    const g = json(drawn(url));
    const shape = JSON.stringify(g.nodes.map((n) => n.sub || n.label).sort());
    expect(seen.get(shape), `${url} repeats the diagram of ${seen.get(shape)}`).toBeUndefined();
    seen.set(shape, url);
  }
  await page.goto(`${BASE}en/features/regular-check-ins/`);
  const drawing = page.locator('[data-diagram]');
  await drawing.locator('[data-graph-canvas]').scrollIntoViewIfNeeded();
  await expect(drawing.locator('[data-graph-fit]')).toBeVisible();
  expect(page.consoleErrors).toEqual([]);
});

// ---- the sidebar --------------------------------------------------------------------------------

for (const [l, hub] of [['cs', 'konektory/detekce/'], ['en', 'en/connectors/detection/']]) {
  test(`${l}: a deep link opens its own branch and marks one current page`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    for (const leaf of [leaves(l, 'connectors_detection')[0], leaves(l, 'connectors_release').at(-1)]) {
      await page.goto(BASE + leaf.path);
      const here = page.locator('#sidebar [aria-current="page"]');
      await expect(here).toHaveCount(1);
      await expect(here).toHaveText(leaf.title);
      await expect(here).toBeInViewport();
    }
    await expect(page.locator('#sidebar [data-sidebar-section="connectors_detection"] > details')).toHaveJSProperty('open', false);
    await page.goto(BASE + hub);
    await expect(page.locator('#sidebar [aria-current="page"]').first()).toBeInViewport();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(1440);
  });
}

test('a branch the reader opened stays open on the next page, and the menu keeps its scroll', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 600 });
  await page.goto(BASE);
  const branch = page.locator('[data-sidebar-section="connectors_release"] > details');
  await branch.locator('> summary').focus();
  await page.keyboard.press('Enter');
  await expect(branch).toHaveJSProperty('open', true);
  const box = page.locator('[data-sidebar-scroll]');
  await box.evaluate((e) => { e.scrollTop = 120; });
  await page.goto(`${BASE}otazky/`);
  await expect(branch).toHaveJSProperty('open', true);
  await page.goto(`${BASE}o-projektu/`);
  await branch.locator('> summary').click();
  await page.goto(BASE);
  await expect(branch).toHaveJSProperty('open', false);
});

test('without storage the site works and every branch starts as built', async ({ page }) => {
  await page.addInitScript(() => {
    for (const name of ['localStorage', 'sessionStorage']) {
      Object.defineProperty(window, name, { get() { throw new DOMException('blocked', 'SecurityError'); } });
    }
  });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(`${BASE}simulace/bezne-potvrzeni/?step=3`);
  await page.goto(`${DET}potvrzeni-e-mailem/`);
  await expect(page.locator('#sidebar [aria-current="page"]')).toBeVisible();
  await expect(page.locator('[data-back]')).toBeHidden();
  await page.locator('[data-sidebar-section="rules"] > details > summary').click();
  await expect(page.locator('[data-sidebar-section="rules"] > details li').first()).toBeVisible();
  expect(page.consoleErrors).toEqual([]);
});

test('on a phone the drawer leads to the finder and the longest names wrap', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 700 });
  await page.goto(`${BASE}en/connectors/release/`);
  await page.locator('[data-drawer-toggle=sidebar]').click();
  const wide = await page.locator('#sidebar').evaluate((e) => [...e.querySelectorAll('a')].filter((a) => a.scrollWidth > a.clientWidth + 1).length);
  expect(wide).toBe(0);
  await page.locator('[data-find]').click();
  await expect(page.locator('#site-search')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('#site-search')).toBeHidden();
  await expect(page.locator('#main-content')).toHaveJSProperty('inert', false);
  expect(page.consoleErrors).toEqual([]);
});

// ---- the finder ---------------------------------------------------------------------------------

const find = async (page, q) => {
  await page.locator('#site-search').fill(q);
  await expect(page.locator('[data-finder] [role=status]')).not.toHaveText('');
};
const hits = (page, kind) => page.locator(`[data-find-group="${kind}"] [data-hit]`);

test('the finder: diacritics, synonyms, directions and a way on from nothing', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(BASE);
  await page.keyboard.press('/');
  await expect(page.locator('#site-search')).toBeFocused();
  await page.keyboard.type('a/b');
  await expect(page.locator('#site-search')).toHaveValue('a/b');
  // "e-mail" meets an input and an output, each told apart by its role and its direction.
  await find(page, 'e-mail');
  await expect(hits(page, 'input').first()).toContainText('mail');
  await expect(hits(page, 'output').first()).toContainText('mail');
  expect(await hits(page, 'input').first().getAttribute('href')).toContain('/detekce/');
  expect(await hits(page, 'output').first().getAttribute('href')).toContain('/predani/');
  // The three webhooks are three contracts.
  await find(page, 'webhook');
  await expect(hits(page, 'input')).toHaveCount(2);
  await expect(hits(page, 'output')).toHaveCount(1);
  const found = {};
  for (const q of ['výpadek', 'vypadek', 'VYPADEK']) {
    await find(page, q);
    await expect(page.locator('[data-hit][href*="/vypadek-kontaktu/"]').first()).toBeVisible();
    found[q] = await page.locator('[data-hit]').evaluateAll((as) => as.map((a) => a.href));
  }
  expect(found.vypadek).toEqual(found['výpadek']);
  expect(found.VYPADEK).toEqual(found['výpadek']);
  await find(page, 'podpis');
  await expect(page.locator('[data-hit][href$="/podepsany-git-commit/"]')).toBeVisible();
  await find(page, 'GitHub');
  expect(await page.locator('[data-hit]').count()).toBeGreaterThan(2);
  await find(page, 'ochranná lhůta');
  await expect(page.locator('[data-hit][href$="/eskalace-a-ochranna-lhuta/"]').first()).toBeVisible();
  // The exact name comes first.
  await find(page, 'editor plánu');
  await expect(page.locator('[data-hit]').first()).toHaveAttribute('href', /vizualni-editor/);
  // Nothing: how to go on, and clearing returns to the suggestions.
  await page.locator('#site-search').fill('qqqqzzzz');
  await expect(page.locator('[data-find-none]')).toBeVisible();
  // Enter with nothing found goes nowhere and keeps the words.
  const here = page.url();
  await page.locator('#site-search').press('Enter');
  await expect(page.locator('[data-find-none]')).toBeVisible();
  expect(page.url()).toBe(here);
  await page.locator('[data-find-none] button').click();
  await expect(page.locator('[data-try]').first()).toBeVisible();
  await page.locator('[data-try]').first().click();
  await expect(hits(page, 'input').first()).toBeVisible();
  expect(page.consoleErrors).toEqual([]);
});

for (const [l, asked] of [
  ['cs', { 'konektory/detekce/': ['Jak se mám ozývat?', 'jak se mám ozvat'], 'konektory/predani/': ['Komu se co předá?', 'kdo co dostane'], 'scenare/vypadek-kontaktu/': ['výpadek připojení', 'nemám internet', 'spadne připojení'] }],
  ['en', { 'en/connectors/detection/': ['how should I check in'], 'en/connectors/release/': ['who gets what'], 'en/use-cases/contact-outage/': ['connection drops', 'offline', 'what happens when the connection drops?'] }],
]) {
  test(`${l}: a visitor's own question finds its page, and Enter opens it`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(l === 'cs' ? BASE : `${BASE}en/`);
    await page.keyboard.press('/');
    await expect(page.locator('[data-questions] a')).toHaveCount(3);
    for (const [path, questions] of Object.entries(asked)) {
      for (const q of questions) {
        await page.locator('#site-search').fill(q);
        await expect(page.locator('[data-find-group] [data-hit]').first(), q).toHaveAttribute('href', new RegExp(`${path}$`));
      }
      await expect(page.locator(`[data-questions] a >> ${linkTo(BASE + path)}`)).toHaveCount(1);
    }
    // Half of the words answered is still an answer; small words alone are weighed as they are.
    await page.locator('#site-search').fill('webhook qqqzzz');
    await expect(hits(page, 'input').first()).toBeVisible();
    await page.locator('#site-search').fill(l === 'cs' ? 'co když' : 'what if');
    await page.locator('#site-search').fill('webhook');
    await expect(hits(page, 'output')).toHaveCount(1);
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/webhook/);
  });
}

test('the finder by keyboard: down, up, open, and back to where it was', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${BASE}en/`);
  const opener = page.locator('nav[aria-label=Main] button[aria-haspopup=dialog]');
  await opener.focus();
  await page.keyboard.press('Enter');
  await find(page, 'outage');
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('#site-search')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('[data-hit]').first()).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('#site-search')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(opener).toBeFocused();
  await page.keyboard.press('Enter');
  await page.keyboard.press('ArrowDown');
  const href = await page.locator('[data-hit]').first().getAttribute('href');
  await page.keepCoverage();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(href);
});

test('a word only the text carries is found as a mention; more hits lead into the catalogue', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${BASE}en/`);
  await page.keyboard.press('/');
  // A word of some page's text that no name, alias or description carries.
  const names = siteText('gen/nav/search.en.json').toLowerCase();
  const word = json('search_index.en.json').flatMap((d) => d.body.toLowerCase().match(/\b[a-z]{7,}\b/g) || [])
    .find((w) => !names.includes(w.slice(0, 5)));
  await page.locator('#site-search').fill(word);
  await expect(page.locator('[data-find-group="body"] [data-hit]').first()).toBeVisible();
  await find(page, 'access');
  const more = page.locator('[data-find-group="output"] h3 a');
  await expect(more).toBeVisible();
  const n = Number((await page.locator('[data-find-group="output"] [data-find-cut]').textContent()).split(' / ')[1]);
  await more.click();
  await expect(page).toHaveURL(/\/release\/\?q=access$/);
  await expect(page.locator('#atlas-q')).toHaveValue('access');
  expect(Number(await page.locator('[data-atlas-count]').textContent()), 'the catalogue finds what the finder found').toBeGreaterThanOrEqual(n);
});

test('the finder says when its index cannot be loaded, and a click beside it closes it', async ({ page }) => {
  await page.route('**/gen/nav/search.*', (r) => r.abort());
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(BASE);
  await page.keyboard.press('/');
  await expect(page.locator('[data-find-error]')).toBeVisible();
  await page.mouse.click(5, 500);
  await expect(page.locator('#site-search')).toBeHidden();
});

// ---- the catalogue ------------------------------------------------------------------------------

test('the catalogue tree answers to the keys of a tree', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto(DET);
  const tree = page.locator('[data-tree-root]');
  await expect(tree).toHaveAttribute('role', 'tree');
  const groups = await page.locator('[data-tree-node] > [data-tree-item] > span:nth-of-type(1)').allTextContents();
  const folder = page.locator('[data-tree-node]').first().locator('> [data-tree-item]');
  await expect(tree.locator('[tabindex="0"]')).toHaveCount(1);
  await folder.focus();
  await page.keyboard.press('End');
  expect(await focused(page)).toContain(groups.at(-1));
  await page.keyboard.press('Home');
  await expect(folder).toBeFocused();
  await expect(folder).toHaveAttribute('aria-expanded', 'false');
  await page.keyboard.press('ArrowRight');
  await expect(folder).toHaveAttribute('aria-expanded', 'true');
  await expect(folder).toBeFocused();
  await page.keyboard.press('ArrowRight');
  const first = page.locator('[data-tree-leaves] a').first();
  await expect(first).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(first).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowUp');
  await expect(first).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(folder).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(folder).toHaveAttribute('aria-expanded', 'false');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowUp');
  await expect(folder).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(folder).toHaveAttribute('aria-expanded', 'true');
  await page.keyboard.press(' ');
  await expect(folder).toHaveAttribute('aria-expanded', 'false');
  // A letter moves to the next entry that starts with it; an unused key is the browser's.
  await page.keyboard.press(groups[1][0].toLowerCase());
  expect(await focused(page)).toContain(groups[1]);
  await page.keyboard.press('F2');
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Home');
  // The mouse folds too, and folding never leaves the focus on something hidden.
  await folder.click();
  await first.focus();
  await folder.click();
  await expect(folder).toHaveAttribute('aria-expanded', 'false');
  await folder.click();
  await first.focus();
  await page.keepCoverage();
  await page.keyboard.press(' ');
  await expect(page).toHaveURL(BASE + leaves('cs', 'connectors_detection')[0].path);
  expect(page.consoleErrors).toEqual([]);
});

test('a task in the sidebar opens its branch of the tree, on arrival and in place', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const groups = items('cs').find((i) => i.key === 'connectors_release').groups;
  await page.goto(BASE + groups[1].path);
  const node = (g) => page.locator(`[id="${g.path.split('#')[1]}"]`);
  await expect(node(groups[1])).toHaveAttribute('data-open', '');
  await expect(node(groups[0])).not.toHaveAttribute('data-open', '');
  await page.locator(`#sidebar a >> ${linkTo(BASE + groups[4].path)}`).click();
  await expect(node(groups[4])).toHaveAttribute('data-open', '');
  await expect(node(groups[4])).toBeInViewport();
});

test('filters: chips, one and all removed, Back and Forward, a shared address', async ({ page }) => {
  await page.goto(REL);
  const of = (f) => inventory.filter((c) => c.family === 'release' && f(c)).length;
  const all = of(() => true);
  const pub = of((c) => c.visibility === 'public');
  const both = of((c) => c.visibility === 'public' && c.reversibility === 'irreversible');
  await pickValue(page, 'visibility', 'public');
  await expect(count(page)).toHaveText(String(pub));
  await pickValue(page, 'reversibility', 'irreversible');
  await expect(count(page)).toHaveText(String(both));
  await expect(page.locator('[data-chip]')).toHaveCount(2);
  await expect(page).toHaveURL(`${REL}?visibility=public&reversibility=irreversible`);
  // The tree says how much of each task is left, and an open menu stays at its button.
  const left = await page.locator('[data-tree-count]').allTextContents();
  expect(left.map((t) => Number(t.split(' / ')[0])).reduce((a, b) => a + b)).toBe(both);
  await menu(page, 'visibility').click();
  await page.locator('[data-facet="visibility"] input[value="recipients"]').check();
  await page.locator('[data-facet="visibility"] input[value="recipients"]').uncheck();
  await expect.poll(async () => {
    const b = await menu(page, 'visibility').boundingBox();
    const m = await page.locator('#dd-visibility').boundingBox();
    // Below its button, or above it where the window ends.
    return Math.min(Math.abs(m.y - (b.y + b.height)), Math.abs(b.y - (m.y + m.height)));
  }).toBeLessThan(24);
  await page.keyboard.press('Escape');
  await page.goBack();
  await page.goBack();
  await page.goBack();
  await expect(count(page)).toHaveText(String(pub));
  await page.goForward();
  await expect(count(page)).toHaveText(String(both));
  await page.reload();
  await expect(count(page)).toHaveText(String(both));
  await page.locator('[data-chip="public"]').click();
  await expect(page.locator('[data-chip]')).toHaveCount(1);
  await page.locator('#atlas-q').fill('zveřejnění');
  const accents = await count(page).textContent();
  await page.locator('#atlas-q').fill('zverejneni');
  await expect(count(page)).toHaveText(accents);
  await page.locator('[data-chip="zverejneni"]').click();
  await expect(page.locator('#atlas-q')).toHaveValue('');
  await page.getByRole('button', { name: 'Zrušit filtry' }).click();
  await expect(count(page)).toHaveText(String(all));
  await expect(page).toHaveURL(REL);
  expect(page.consoleErrors).toEqual([]);
});

test('filters work by keyboard alone: open a menu, tick a box, close it, take the chip away', async ({ page }) => {
  await page.goto(REL);
  const all = await count(page).textContent();
  const open = menu(page, 'visibility');
  await open.focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#dd-visibility')).toBeVisible();
  const box = page.locator('[data-facet="visibility"] input').first();
  for (let i = 0; i < 4 && !(await box.evaluate((x) => x === document.activeElement)); i += 1) await page.keyboard.press('Tab');
  await expect(box).toBeFocused();
  await page.keyboard.press('Space');
  await expect(box).toBeChecked();
  await page.keyboard.press('Escape');
  await expect(page.locator('#dd-visibility')).toBeHidden();
  await expect(open).toBeFocused();
  await expect(page).toHaveURL(/\?visibility=\w+$/);
  await expect(count(page)).not.toHaveText(all);
  const chip = page.locator('[data-chip]');
  await chip.focus();
  await page.keyboard.press('Enter');
  await expect(chip).toHaveCount(0);
  await expect(count(page)).toHaveText(all);
  await expect(page).toHaveURL(REL);
  expect(page.consoleErrors).toEqual([]);
});

test('sorting moves the cards themselves and returns them to their groups', async ({ page }) => {
  await page.goto(`${DET}?sort=name`);
  const flat = page.locator('[data-atlas-flat] > li');
  await expect(flat).toHaveCount(inventory.filter((c) => c.family === 'detection').length);
  const names = await flat.locator('a > span:nth-of-type(2)').allTextContents();
  expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, 'cs')));
  await page.locator('#atlas-sort').selectOption('status');
  await expect(page).toHaveURL(/\?sort=status$/);
  const byStatus = await flat.locator('a > span:nth-of-type(2)').allTextContents();
  expect(byStatus).not.toEqual(names);
  await page.goBack();
  await expect(page.locator('#atlas-sort')).toHaveValue('name');
  await expect(flat.locator('a > span:nth-of-type(2)')).toHaveText(names);
  await page.goForward();
  await expect(page.locator('#atlas-sort')).toHaveValue('status');
  await expect(flat.locator('a > span:nth-of-type(2)')).toHaveText(byStatus);
  await page.locator('#atlas-sort').selectOption('group');
  await expect(page).toHaveURL(DET);
  await expect(flat).toHaveCount(0);
  await expect(page.locator('[data-group="channels"] [data-connector]').first()).toBeVisible();
  await page.goto(`${DET}?sort=nonsense&cmp=nobody&status=nobody`);
  await expect(page.locator('#atlas-sort')).toHaveValue('group');
  await expect(page.locator('[data-atlas-none]')).toBeVisible();
});

test('comparison starts from a detail page and from the results', async ({ page }) => {
  await page.goto(`${REL}zverejneni-webove-stranky/`);
  await page.locator('[data-compare-similar]').click();
  const table = page.locator('[data-atlas-compare]');
  await expect(page.locator('#cmp')).toBeFocused();
  expect(await table.locator('th[scope=col]').count()).toBeGreaterThan(1);
  await expect(table.locator('tr').nth(1)).toContainText('Komu');
  expect((await table.locator('td').allTextContents()).filter((t) => !t.trim())).toEqual([]);
  await page.goto(DET);
  await page.locator('[data-compare]').nth(0).check();
  await page.locator('[data-compare]').nth(1).check();
  await page.locator('[data-compare-go]').click();
  await expect(page.locator('#cmp')).toBeFocused();
  await page.goBack();
  await expect(page.locator('[data-compare]').nth(1)).not.toBeChecked();
});

test('a task link of the menu keeps the filters, opens its folder every time and takes the keys', async ({ page }) => {
  for (const [w, h] of [[1280, 900], [390, 844]]) {
    await page.setViewportSize({ width: w, height: h });
    await page.goto(`${BASE}en/connectors/detection/?status=simulated`);
    const folder = page.locator('#answer-the-challenge [data-tree-item]').first();
    for (const round of [1, 2]) {
      if (w < 1024) await page.locator('[data-drawer-toggle="sidebar"]').click();
      const link = page.locator('#sidebar a[href$="#answer-the-challenge"]');
      await link.click();
      await expect(folder, `round ${round}`).toHaveAttribute('aria-expanded', 'true');
      await expect(folder).toBeFocused();
      await expect(page).toHaveURL(/\?status=simulated#answer-the-challenge$/);
      await page.keyboard.press('ArrowLeft');
      await expect(folder).toHaveAttribute('aria-expanded', 'false');
    }
  }
});

test('the language switch leads to the same task', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${DET}?status=simulated#odpovedet-na-vyzvu`);
  await page.locator('nav a[data-lang-switch]').click();
  await expect(page).toHaveURL(/\/en\/connectors\/detection\/\?status=simulated#answer-the-challenge$/);
  await expect(page.locator('#answer-the-challenge [data-tree-item]').first()).toHaveAttribute('aria-expanded', 'true');
});

// ---- from an item to its moment and back ---------------------------------------------------------

// The walks the brief asks for: item, scenario, what the run covers.
for (const [from, to, coverage] of [
  ['feature:regular-challenges', 'regular-check-in', 'direct'], ['feature:trusted-contacts', 'friend-confirmation', 'direct'],
  ['feature:escalation-grace', 'late-reply', 'direct'], ['feature:evidence-verification', 'forged-replies', 'direct'],
  ['feature:evidence-verification', 'activity-not-proof', 'direct'], ['connector:provider-health-observer', 'contact-outage', 'direct'],
  ['connector:distributed-node-observation', 'no-node-agreement', 'direct'], ['connector:distributed-node-observation', 'recovery-after-outage', 'direct'],
  ['feature:separate-effect-conditions', 'confidential-bundle', 'intended'], ['feature:separate-effect-conditions', 'cautious-policy', 'intended'],
  ['connector:private-document-handover', 'archive-handover', 'direct'], ['connector:encrypted-archive', 'archive-handover', 'intended'],
  ['connector:trusted-friend-attestation', 'friend-confirmation', 'direct'], ['connector:infrastructure-runbook', 'maintainer-handover', 'direct'],
  ['connector:repository-succession', 'maintainer-handover', 'intended'], ['connector:email-check-in', 'regular-check-in', 'explains'],
]) {
  test(`${from} is seen in ${to}: ${coverage}`, () => {
    const r = relations.find((x) => x.from === from && x.to === `use_case:${to}`);
    expect(r, 'the link exists').toBeTruthy();
    expect(r.coverage).toBe(coverage);
  });
}

// The main button of a page opens the run that answers its reader, not just any run that names it.
test('the first scenario offered is the one the item is about', () => {
  for (const [item, scenario] of [
    ['feature:regular-challenges', 'regular-check-in'], ['feature:trusted-contacts', 'friend-confirmation'],
    ['feature:escalation-grace', 'late-reply'], ['feature:evidence-verification', 'forged-replies'],
    ['feature:separate-effect-conditions', 'confidential-bundle'],
    ['connector:email-check-in', 'regular-check-in'], ['connector:provider-health-observer', 'contact-outage'],
    ['connector:distributed-node-observation', 'no-node-agreement'], ['connector:encrypted-archive', 'archive-handover'],
    ['connector:repository-succession', 'maintainer-handover'], ['connector:operational-handover', 'maintainer-handover'],
    ['connector:infrastructure-runbook', 'maintainer-handover'],
  ]) {
    const first = relations.find((x) => x.from === item && x.to.startsWith('use_case:'));
    expect(first.to, item).toBe(`use_case:${scenario}`);
  }
  for (const [page, run] of [
    ['konektory/predani/predani-repozitare-nastupci/', 'simulace/predani-projektu-nastupci/?step='],
    ['en/connectors/release/repository-transfer-to-successor/', 'en/simulate/project-handover-to-successor/?step='],
  ]) {
    const html = siteText(`${page}index.html`);
    const main = html.slice(html.indexOf('<main'));
    const runs = hrefsIn(main, BASE + page).map((h) => h.slice(BASE.length)).filter((h) => /^(en\/simulate|simulace)\//.test(h));
    expect(runs[0], page).toContain(run);
  }
});

test('question to proof and back: outage → unknown state → the rule → back to the step', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(BASE);
  await page.locator('[data-sidebar-section="connectors_detection"] > details > summary').click();
  await page.locator('[data-sidebar-group="detection-watch"] > details > summary').click();
  await page.locator('#sidebar a[href*="pozorovatel-zdravi"]').click();
  await expect(page.locator('[data-task]')).toBeVisible();
  await page.locator('[data-walk="contact-outage"] [data-scenario-simulation]').click();
  const r = relations.find((x) => x.from === 'connector:provider-health-observer' && x.to === 'use_case:contact-outage');
  await expect(page).toHaveURL(new RegExp(`/simulace/vypadek-kontaktu/\\?step=${r.step}#s${r.step}$`));
  // The player and its controls are on the screen, not scrolled past.
  await expect(page.locator(`[data-step="${r.step}"]`)).toBeInViewport();
  await page.waitForLoadState('load');
  await expect(page.locator(`[data-step="${r.step}"]`)).toBeInViewport();
  await page.locator(`[data-step="${r.step}"] a[href*="/pravidla/"]`).click();
  await expect(page).toHaveURL(/\/pravidla\//);
  const back = page.locator('[data-back] a');
  await expect(back).toContainText(String(r.step));
  await page.locator('#features + ul a').first().click();
  await expect(page).toHaveURL(/\/funkce\//);
  await back.click();
  await expect(page).toHaveURL(new RegExp(`/simulace/vypadek-kontaktu/\\?step=${r.step}$`));
  await expect(page.locator(`[data-step="${r.step}"]`)).toBeVisible();
  // A page that explains no part of the scenario ends the journey.
  await page.goto(`${BASE}o-projektu/`);
  await page.goto(`${BASE}pravidla/neznamy-stav/`);
  await expect(page.locator('[data-back]')).toBeHidden();
  // The other language has its own way; a page of another site is never a way back.
  await page.goto(`${BASE}en/rules/`);
  await page.goto(`${BASE}en/connectors/detection/`);
  await page.locator('[data-connector] a').first().click();
  await expect(page.locator('[data-back]')).toBeHidden();
  await page.evaluate(() => sessionStorage.setItem('gf:thread', JSON.stringify({ path: '//elsewhere.example/', lang: 'en', title: 'x' })));
  await page.reload();
  await expect(page.locator('[data-back]')).toBeHidden();
});

test('from a scenario a detail leads back to it', async ({ page }) => {
  await page.goto(`${BASE}en/use-cases/regular-check-in/`);
  await page.locator('#rules + ul a').first().click();
  await expect(page.locator('[data-back] a')).toContainText('Back to the scenario');
  await page.locator('[data-back] a').click();
  await expect(page).toHaveURL(`${BASE}en/use-cases/regular-check-in/`);
});

for (const step of ['99', '0', 'abc']) {
  test(`a link to the missing step ${step} opens the start and says so`, async ({ page }) => {
    await page.goto(`${BASE}en/simulate/regular-check-in/?step=${step}`);
    await expect(page.locator('[data-step-missing]')).toBeVisible();
    await expect(page.locator('[data-step="1"]')).toBeVisible();
    await expect(page).toHaveURL(/\/regular-check-in\/(\?step=1)?$/);
    expect(page.consoleErrors).toEqual([]);
  });
}

// ---- without JavaScript --------------------------------------------------------------------------

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the sidebar unfolds, the tree is a list of links and the steps are links', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(DET);
    await expect(page.locator('[data-tree-leaves] a').first()).toBeVisible();
    await expect(page.locator('[data-find]')).toBeHidden();
    await page.locator('[data-sidebar-section="rules"] > details > summary').click();
    await page.locator('[data-sidebar-section="rules"] > details a').first().click();
    await expect(page).toHaveURL(/\/pravidla\/[^/]+\/$/);
    await page.goto(BASE + leaves('cs', 'features')[0].path);
    await expect(page.locator('[data-walk] [data-scenario-simulation]').first()).toHaveAttribute('href', /\?step=\d+#s\d+$/);
  });
  test('on a phone a plain link leads to the site map and no dead button is shown', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(DET);
    await expect(page.locator('[data-js]').filter({ visible: true })).toHaveCount(0);
    await page.locator('nav[aria-label=Main] a[href="#site-map"]').click();
    await expect(page.locator('#site-map a').first()).toBeInViewport();
  });
});

test('a browser that refuses storage still follows the dark system', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(window, 'localStorage', { get() { throw new Error('refused'); } }));
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto(BASE);
  await expect(page.locator('html')).toHaveClass(/dark/);
});
