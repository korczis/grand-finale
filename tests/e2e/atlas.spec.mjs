// The connector atlas: every connector of the public inventory has a page in both languages,
// reachable from its family's explorer; the explorer filters, compares and keeps its state in the
// URL; the page is complete without JavaScript; a connector page shows the status the inventory
// derived, leads into a simulation and back to its use cases; no built page carries anything
// that looks like a live credential.
import fs from 'node:fs';
import path from 'node:path';
import { BASE, LIVE, PUBLIC, expect, linkTo, siteText, sitemapUrls, test } from './fixtures.mjs';

const inventory = JSON.parse(siteText('data/connectors.json'));
const all = inventory.connectors;
const family = (f) => all.filter((c) => c.family === f);
const DET = `${BASE}en/connectors/detection/`;
const REL = `${BASE}en/connectors/release/`;

test('the inventory is complete, public-safe and derived', () => {
  expect(inventory.schema).toBe('grand-finale.connectors/v1');
  expect(family('detection').length).toBeGreaterThanOrEqual(20);
  expect(family('release').length).toBeGreaterThanOrEqual(35);
  for (const c of all) {
    expect(inventory.statuses).toContain(c.status);
    if (c.family === 'release' && c.group === 'secrets') expect(c.visibility).not.toBe('public');
    if (c.status === 'simulated') expect(c.simulated_by.length).toBeGreaterThan(0);
  }
  const urls = new Set(sitemapUrls());
  for (const c of all) {
    expect(urls.has(c.url.cs), c.url.cs).toBe(true);
    expect(urls.has(c.url.en), c.url.en).toBe(true);
  }
});

// A search result and llms.txt show no badge, so the description itself says how far it is (I0055).
test('every connector tells search engines and language models its status first', () => {
  const llms = siteText('llms.txt');
  const decode = (s) => s.replaceAll('&#39;', "'").replaceAll('&#x27;', "'").replaceAll('&quot;', '"').replaceAll('&amp;', '&');
  for (const c of all) {
    for (const lang of ['cs', 'en']) {
      const url = c.url[lang];
      const html = siteText(`${url.slice(BASE.length)}index.html`);
      const label = html.match(new RegExp(`data-status="${c.status}"[^>]*>[\\s\\S]*?</svg>([^<]+)</span>`))[1].trim();
      for (const name of ['name="description"', 'property="og:description"', 'name="twitter:description"']) {
        const said = decode(html.match(new RegExp(`<meta ${name} content="([^"]*)"`))[1]);
        expect(said.toLowerCase().startsWith(`${label}. `), `${url} ${name}: ${said}`).toBe(true);
      }
      const line = llms.split('\n').find((l) => l.includes(`](${url}): `));
      expect(line.split('): ').pop().toLowerCase().startsWith(`${label}. `), line).toBe(true);
    }
  }
});

// No example publishes or hands over a key, so none of them may read as simulated (I0058); what an
// example does give still does: a defensive run sends a simulated notice (D20, I0402), so the
// notice connectors are simulated by it.
test('a connector is simulated only when an example runs what is its own', () => {
  const status = Object.fromEntries(all.map((c) => [c.id, c.status]));
  for (const c of family('release').filter((x) => x.visibility === 'public')) expect(c.status, c.id).not.toBe('simulated');
  for (const id of ['encrypted-archive', 'multi-recipient-package', 'recovery-package', 'independent-witness']) expect(status[id], id).toBe('documented');
  for (const id of ['private-document-handover', 'photo-video-delivery', 'infrastructure-runbook', 'email-message', 'team-escalation']) expect(status[id], id).toBe('simulated');
});

// I0174: what every connector page answers. A run is shown only where the connector's own part ran;
// elsewhere the walk is labelled as an explanation, and
// the only form is the settings of a built connector (I0507), which sends nothing.
test('every connector page answers the same questions and shows a run only where one exists', () => {
  const both = ['what', 'who', 'valid', 'story', 'path', 'threats', 'prepare', 'timing', 'failure', 'retention', 'demo', 'faq', 'status', 'io', 'use-cases', 'related', 'audiences'];
  const asks = { detection: new Set(), release: new Set() };
  for (const c of all) for (const url of Object.values(c.url)) {
    const main = siteText(`${url.slice(BASE.length)}index.html`).split(/<main\b/)[1].split('</main>')[0];
    const text = (id) => main.split(new RegExp(`<h2 id="${id}"[^>]*>`))[1]?.split('</h2>')[0].trim();
    for (const id of [...both, ...(c.family === 'release' ? ['summary', 'payload'] : [])]) expect(text(id), `${url} #${id}`).toBeTruthy();
    if (c.family === 'detection') expect(text('payload'), url).toBeUndefined();
    asks[c.family].add(text('valid'));
    const walks = [...main.matchAll(/data-walk="[^"]+" data-coverage="(\w+)"/g)].map((m) => m[1]);
    if (c.status === 'simulated') expect(walks, url).toContain('direct');
    else {
      expect([...new Set(walks)], url).toEqual(['intended']);
      // A reader sees it in words, above the title of the run and again below it.
      const cards = main.split('data-coverage="intended"').slice(1);
      const [label, hint] = url.startsWith(`${BASE}en/`) ? ['Not built yet; the run shows the decision', 'Do not look for it in the simulation.'] : ['Ještě není postavené, běh ukazuje rozhodnutí', 'V simulaci ho nehledej.'];
      for (const card of cards) {
        expect(card.split('<h3')[0], `${url}: label`).toContain(label);
        expect(card.split('</li>')[0], `${url}: hint`).toContain(hint);
      }
    }
    // Its settings form and its trial are the page's only fields. Neither section holds another
    // one, so the first end is its own.
    const cut = (html, mark) => {
      const [before, own] = html.split(new RegExp(`<section[^>]*${mark}=`));
      return [before + (own?.slice(own.indexOf('</section>')) ?? ''), own !== undefined];
    };
    const [noForm, form] = cut(main, 'data-connector-form');
    expect(form, `${url}: the settings form`).toBe(c.contract.state === 'built');
    const [rest, trial] = cut(noForm, 'data-connector-trial');
    if (trial) expect(c.contract.state, `${url}: only a built connector is tried`).toBe('built');
    // The view switch and the search of a figure's table are ways to look, not a form.
    const looks = rest.replace(/<(select|input)[^>]*data-(?:view-select|table-(?:search|facet))[^>]*>/g, '');
    expect(looks, `${url}: another form`).not.toMatch(/<(form|input|textarea|select)\b/);
  }
  // One question per family and language, and never the same one.
  expect([...asks.detection, ...asks.release]).toHaveLength(4);
  expect(new Set([...asks.detection, ...asks.release]).size).toBe(4);
});

// The contract state comes from gf-connect's registry through the inventory, never typed: a built
// connector says it was verified against an emulator, a pending one names its issue and every core
// issue it waits for, in both languages, in a real browser (ADR 0018).
test('every connector page says where it stands in the connector contract', async ({ page }) => {
  const built = all.filter((c) => c.contract.state === 'built');
  const pending = all.filter((c) => c.contract.state !== 'built');
  expect(pending.filter((c) => c.contract.state === 'declined').map((c) => c.id).sort())
    .toEqual(['death-record-evidence', 'legal-document-verification']);
  expect(pending.every((c) => ['pending', 'declined'].includes(c.contract.state))).toBe(true);
  expect(built.every((c) => c.contract.verified === 'emulator')).toBe(true);
  for (const c of pending) expect(c.contract.waits_for.length, c.id).toBeGreaterThan(0);
  for (const c of all) {
    for (const lang of ['cs', 'en']) {
      const html = siteText(`${c.url[lang].slice(BASE.length)}index.html`);
      expect(html, `${c.id} ${lang}`).toContain(`data-contract="${c.contract.state}"`);
      if (c.contract.state !== 'built') {
        expect(html).toContain(`<code>${c.contract.issue}</code>`);
        for (const i of c.contract.waits_for) expect(html, `${c.id} ${lang}`).toContain(`<code>${i}</code>`);
      }
      expect(html).not.toContain('[[missing');
    }
  }
  const one = pending[0];
  await page.goto(one.url.cs);
  const said = page.locator('[data-contract="pending"]');
  await expect(said).toBeVisible();
  await expect(said).toContainText(one.contract.issue);
  await page.goto(built.find((c) => c.family === 'release').url.en);
  await expect(page.locator('[data-contract="built"]')).toContainText('emulator');
});

test('no built page carries a credential-shaped string', () => {
  test.skip(LIVE, 'scans the local build');
  const bad = /-----BEGIN [A-Z ]*PRIVATE KEY-----|\bghp_[A-Za-z0-9]{20,}|\bAKIA[0-9A-Z]{16}\b|\bxox[bp]-[0-9A-Za-z-]{10,}/;
  const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(d, e.name);
    return e.isDirectory() ? walk(p) : /\.(html|json|txt|xml)$/.test(e.name) ? [p] : [];
  });
  const hits = walk(PUBLIC).filter((f) => bad.test(fs.readFileSync(f, 'utf8')));
  expect(hits).toEqual([]);
});

for (const [url, fam] of [[DET, 'detection'], [REL, 'release']]) {
  test(`the ${fam} explorer lists every ${fam} connector`, async ({ page }) => {
    await page.goto(url);
    await expect(page.locator('[data-connector]')).toHaveCount(family(fam).length);
    await expect(page.locator('[data-atlas-count]')).toHaveText(String(family(fam).length));
    for (const c of family(fam)) {
      await expect(page.locator(`[data-connector="${c.id}"] a`)).toLinkTo(c.url.en);
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

test('search, facets and reset filter the cards and live in the URL', async ({ page }) => {
  await page.goto(DET);
  const total = family('detection').length;
  await page.locator('#atlas-q').fill('git');
  await expect(page).toHaveURL(/\?q=git$/);
  const shown = Number(await page.locator('[data-atlas-count]').textContent());
  expect(shown).toBeGreaterThan(0);
  expect(shown).toBeLessThan(total);
  await expect(page.locator('[data-connector="git-signed-commit"]')).toBeVisible();
  await page.locator('#atlas-q').fill('');
  await page.locator('[data-facet-open="group"]').click();
  await page.locator('[data-facet="group"] input[value="crypto"]').check();
  await expect(page).toHaveURL(/\?group=crypto$/);
  const crypto = family('detection').filter((c) => c.group === 'crypto').length;
  await expect(page.locator('[data-atlas-count]')).toHaveText(String(crypto));
  await expect(page.locator('[data-group="people"]')).toBeHidden();
  await page.reload();
  await expect(page.locator('[data-facet="group"] input[value="crypto"]')).toBeChecked();
  await expect(page.locator('[data-atlas-count]')).toHaveText(String(crypto));
  await page.locator('[data-facet-open="group"]').click();
  await page.locator('[data-facet="group"] input[value="crypto"]').uncheck();
  await expect(page.locator('[data-atlas-count]')).toHaveText(String(total));
  await page.locator('#atlas-q').fill('zzzz-nothing-matches');
  await expect(page.locator('[data-atlas-none]')).toBeVisible();
  await page.getByRole('button', { name: 'Clear filters' }).click();
  await expect(page.locator('[data-atlas-none]')).toBeHidden();
  await expect(page.locator('[data-atlas-count]')).toHaveText(String(total));
  await expect(page).toHaveURL(DET);
});

test('a use-case facet and a group page from the atlas root filter the release family', async ({ page }) => {
  await page.goto(`${BASE}en/connectors/`);
  await page.locator(`[data-family="release"] a >> ${linkTo(`${REL}group/secrets/`)}`).click();
  await expect(page).toHaveURL(`${REL}group/secrets/`);
  await page.locator('[data-explore]').click();
  await expect(page).toHaveURL(/release\/\?group=secrets$/);
  const secrets = family('release').filter((c) => c.group === 'secrets');
  await expect(page.locator('[data-atlas-count]')).toHaveText(String(secrets.length));
  await page.goto(`${REL}?use_case=archive-handover`);
  const n = family('release').filter((c) => c.use_cases.includes('archive-handover')).length;
  await expect(page.locator('[data-atlas-count]')).toHaveText(String(n));
});

for (const [lang, url] of [['cs', 'konektory/'], ['en', 'en/connectors/']]) {
  test(`every built connector is shown by its parts, each leading to its evidence (${lang})`, async ({ page, request }) => {
    await page.goto(BASE + url);
    const rows = page.locator('[data-table="parts"] tbody tr');
    const built = all.filter((c) => c.contract?.state === 'built');
    expect(built.length).toBeGreaterThan(0);
    await expect(rows).toHaveCount(built.length);
    // The tests, the proof and the benchmark are there for each one: no dash.
    for (const part of ['tests', 'proof', 'bench', 'rules']) {
      await expect(rows.locator(`[data-connector-part="${part}"] a`)).toHaveCount(built.length);
    }
    const api = rows.first().locator('[data-connector-part="api"] a');
    expect((await request.get(new URL(await api.getAttribute('href'), page.url()).href)).ok()).toBe(true);
    // A dash (a part still missing) must not widen the page on a phone: the table scrolls, not the page.
    const size = page.viewportSize();
    await page.setViewportSize({ width: 390, height: 844 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
    await page.setViewportSize(size);
    // A search leaves the connector asked for, and its form is one click away.
    const name = (await rows.nth(3).locator('th').innerText()).trim();
    await page.locator('#parts-q').fill(name);
    const found = page.locator('[data-table="parts"] tbody tr:not([hidden])').filter({ hasText: name });
    await found.first().locator('[data-connector-part="form"] a').click();
    await expect(page.locator('#configure')).toBeInViewport();
  });
}

test('comparison: two to four connectors side by side, kept in the URL', async ({ page }) => {
  await page.goto(REL);
  const ids = family('release').slice(0, 5).map((c) => c.id);
  await expect(page.locator('[data-atlas-compare]')).toBeHidden();
  await page.locator(`[data-compare="${ids[0]}"]`).check();
  await expect(page.locator('[data-atlas-compare]')).toBeHidden();
  await page.locator(`[data-compare="${ids[1]}"]`).check();
  await expect(page.locator('[data-atlas-compare]')).toBeVisible();
  await expect(page.locator('[data-atlas-compare] tr').first().locator('th[scope=col]')).toHaveCount(2);
  // What is picked stays in view with its count; at four the rest cannot be ticked and it says so.
  for (const id of ids.slice(2, 4)) await page.locator(`[data-compare="${id}"]`).check();
  await expect(page.locator('[data-compare-bar]')).toBeInViewport();
  await expect(page.locator('[data-compare-bar]')).toContainText('4 / 4. Four is the most to compare');
  await expect(page.locator(`[data-compare="${ids[4]}"]`)).toBeDisabled();
  await expect(page).toHaveURL(new RegExp(`cmp=${ids.slice(0, 4).join('%2C')}$`));
  await page.locator(`[data-compare="${ids[3]}"]`).uncheck();
  await expect(page.locator(`[data-compare="${ids[4]}"]`)).toBeEnabled();
  await page.reload();
  await expect(page.locator('[data-atlas-compare] tr').first().locator('th[scope=col]')).toHaveCount(3);
  await page.getByRole('button', { name: 'Clear comparison' }).click();
  await expect(page.locator('[data-atlas-compare]')).toBeHidden();
  await expect(page).toHaveURL(REL);
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 } });
  test('a filter menu opens inside the screen, closes on Escape and gives the focus back', async ({ page }) => {
    await page.goto(REL);
    const button = page.locator('[data-facet-open="status"]');
    const menu = page.locator('[data-facet="status"]');
    await expect(menu).toBeHidden();
    await button.click();
    await expect(button).toHaveAttribute('aria-expanded', 'true');
    await expect(menu).toBeVisible();
    const box = await page.locator('#dd-status').boundingBox();
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(390);
    await menu.locator('input').first().focus();
    await page.keyboard.press('Escape');
    await expect(menu).toBeHidden();
    await expect(button).toBeFocused();
    await expect(button).toHaveAttribute('aria-expanded', 'false');
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    expect(page.consoleErrors).toEqual([]);
  });
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the family page lists every card and hides the controls', async ({ page }) => {
    await page.goto(DET);
    await expect(page.locator('[data-connector]')).toHaveCount(family('detection').length);
    await expect(page.locator('[data-atlas-filters]')).toBeHidden();
    await expect(page.locator('[data-connector="git-signed-commit"]')).toBeVisible();
  });
});

test('journey: home → detection → signed Git commit → use case → simulation', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  await page.goto(`${BASE}en/connectors/`);
  await page.locator('[data-family="detection"] h2 a').click();
  await expect(page).toHaveURL(DET);
  await page.locator('[data-connector="git-signed-commit"] a').click();
  await expect(page.locator('h1')).toHaveText('Checking in with a signed Git commit');
  const git = all.find((c) => c.id === 'git-signed-commit');
  await expect(page.locator('header [data-status]')).toHaveAttribute('data-status', git.status);
  await expect(page.locator('[data-engineers]')).not.toHaveAttribute('open', '');
  await page.locator('#use-cases + ul a[href*="/use-cases/"]').first().click();
  await expect(page.locator('#connectors-detection + ul')).toContainText('Signed Git commit');
  await page.goBack();
  await page.locator('[data-demo]').click();
  await expect(page).toHaveURL(/\/en\/simulate\/[^/]+\/\?step=\d+#s\d+$/);
  await page.locator('[data-run]').click();
  await expect(page.locator('[data-match=true]')).toBeVisible();
});

test('a connector page switches language to its counterpart', async ({ page }) => {
  const git = all.find((c) => c.id === 'git-signed-commit');
  await page.goto(git.url.cs);
  await page.locator('nav [data-lang-switch]').first().click();
  await expect(page).toHaveURL(git.url.en);
});

// I0082: the explorer's controls follow the theme; dark mode shows no white checkbox.
test('the explorer checkboxes take the dark surface in dark mode', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.addInitScript(() => localStorage.setItem('color-theme', 'dark'));
  for (const url of [DET, REL]) {
    await page.goto(url);
    await expect(page.locator('html')).toHaveClass(/dark/);
    const light = await page.locator('main input[type=checkbox]').evaluateAll((els) =>
      els.filter((e) => {
        const m = getComputedStyle(e).backgroundColor.match(/\d+/g).map(Number);
        return (m[0] + m[1] + m[2]) / 3 > 128;
      }).length);
    expect(light, url).toBe(0);
  }
});

// I0084: every release connector answers who gets what, when and who sees it, and every cell
// links to the section it summarises; a detection connector has no such card.
// One test per page: the runner's time limit then bounds a page, not the size of the registry.
// A page with pages below it lists a facet's values, not a connector.
const released = sitemapUrls().filter((u, _, all) => /\/en\/connectors\/release\/[^/]+\/$/.test(u)
  && !all.some((x) => x !== u && x.startsWith(u)));
test('the release index links every release connector, and a detection connector has no such card', async ({ page }) => {
  await page.goto(REL);
  const urls = await page.locator(`main [data-connector] a >> ${linkTo(REL, '^=')}`).evaluateAll((as) => [...new Set(as.map((a) => a.href))]);
  expect(urls.length).toBeGreaterThan(10);
  expect(urls.sort()).toEqual([...released].sort());
  await page.goto(DET);
  const first = await page.locator(`main [data-connector] a >> ${linkTo(DET, '^=')}`).first().evaluate((a) => a.href);
  await page.goto(first);
  await expect(page.locator('[data-handover-summary]')).toHaveCount(0);
});
for (const url of released) {
  test(`a release connector opens with a filled who-gets-what card: ${url.split('/').at(-2)}`, async ({ page }) => {
    await page.goto(url);
    const card = page.locator('[data-handover-summary]');
    await expect(card, url).toHaveCount(1);
    for (const dd of await card.locator('dd').allTextContents()) expect(dd.trim().length, url).toBeGreaterThan(3);
    for (const href of await card.locator('dt a').evaluateAll((as) => as.map((a) => a.getAttribute('href')))) {
      await expect(page.locator(href), `${url} ${href}`).toHaveCount(1);
    }
  });
}
