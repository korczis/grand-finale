// What a rule accepts and what it refuses (I0173): every rule page the sitemap lists shows both
// examples as the engine's own trace events, leading to the simulation step that plays them, and
// names the function and the test that enforce it at the line they stand on; the reader can change
// an example and run the engine (WASM) again, and the browser reaches the build's trace digest when
// nothing is changed (with GF_CLI, the native CLI reaches it too); a proposed rule shows its notice
// and no example.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { parse, stringify } from 'smol-toml';
import { BASE, PUBLIC, ROOT, expect, fileFor, LIVE, siteText, sitemapUrls, test } from './fixtures.mjs';

const rules = parse(fs.readFileSync(path.join(ROOT, 'registry/rules.toml'), 'utf8')).rule;
/** The registry's rule a page shows, by the last part of its address. */
const ruleOf = (url) => {
  const slug = url.split('/').at(-2);
  return rules.find((r) => (url.includes('/en/') ? r.slug_en : r.slug_cs) === slug);
};
const rulePages = sitemapUrls().filter((u) => /\/(pravidla|en\/rules)\/[^/]+\/$/.test(u));

test('every rule has a page in both languages', () => {
  const cs = rulePages.filter((u) => !u.includes('/en/'));
  expect(cs.length).toBe(rules.length);
  expect(rulePages.length).toBe(cs.length * 2);
});

for (const url of rulePages) {
  test(`what it accepts and refuses, and where it is enforced: ${url.slice(BASE.length)}`, async ({ page }) => {
    await page.goto(url);
    const section = page.locator('[data-rule-examples]');
    await expect(section).toBeVisible();
    if (await section.locator('[data-proposed]').count()) {
      // A proposed rule offers no run: no example, no control, no data.
      await expect(section.locator('[data-example], [data-rule-run]')).toHaveCount(0);
      return;
    }
    const steps = [];
    for (const verdict of ['accepts', 'refuses']) {
      const card = section.locator(`[data-example="${verdict}"]`);
      await expect(card).toHaveCount(1);
      // The engine's own words: a kind and a rule id, and its detail.
      const said = (await card.locator('[data-event]').textContent()).trim();
      const [, kind, rule] = /^([a-z]+) · ([a-z0-9_.]+)$/.exec(said);
      await expect(card.locator('[data-detail]')).not.toBeEmpty();
      const href = new URL(await card.locator('[data-example-link]').getAttribute('href'), url).href;
      if (!LIVE) expect(fileFor(href), href).toBeTruthy();
      const step = /\?step=(\d+)#s\1$/.exec(href);
      if (step) steps.push({ href, n: step[1], rule, kind });
      // A changed run is not the simulation itself: the card says what was changed.
      else await expect(card.locator('[data-changes] li').first()).toBeVisible();
    }
    // The page links exactly what the registry names for this rule, no less and no more, each at
    // the line its `fn` stands on.
    const { function: fn, source, test: proof } = ruleOf(url);
    const [proofFile, proofName] = proof?.split('::') ?? [];
    for (const [which, name, file] of [['function', fn, source], ['test', proofName, proofFile]]) {
      const a = page.locator(`[data-enforced="${which}"]`);
      await expect(a, `${which} of ${url}`).toHaveCount(name ? 1 : 0);
      if (!name) continue;
      const [, linked, line] = /\/blob\/main\/(.+)#L(\d+)$/.exec(await a.getAttribute('href'));
      expect(linked).toBe(file);
      await expect(a).toHaveText(`${name} (${file}:${line})`);
      const text = fs.readFileSync(path.join(ROOT, file), 'utf8').split('\n')[Number(line) - 1];
      expect(text, `${file}:${line}`).toMatch(new RegExp(`\\bfn ${name}\\b`));
    }
    expect(page.consoleErrors).toEqual([]);
    // The step a link opens is the one where the engine wrote this example's event.
    for (const { href, n, rule } of steps) {
      await page.goto(href);
      await expect(page.locator(`#s${n}`)).toHaveAttribute('aria-current', 'step');
      await expect(page.locator(`#s${n}`)).toHaveAttribute('data-rule', rule);
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

test('the reader changes an example and the engine decides again', async ({ page }) => {
  const url = `${BASE}en/rules/deliberate-confirmation/`;
  await page.goto(url);
  const data = JSON.parse(siteText('sim/rule/deliberate-confirmation.json'));
  const box = page.locator('[data-rule-run]');
  // Unchanged, the browser's engine reaches the build's trace and the decision the card shows.
  await box.locator('[data-rule-run-button]').click();
  await expect(box.locator('[data-result-same]')).toBeVisible();
  await expect(box.locator('[data-result-unmoved]')).toBeHidden();
  await expect(box.locator('[data-result-decisions]')).toContainText(data.examples[0].expect.rule);
  // The refused example without its forged reply: the refusal is gone and the trace differs.
  await box.locator('[data-pick="refuses"]').check();
  await expect(box.locator('[data-rule-result]')).toBeHidden();
  const events = box.locator('[data-events-of="1"]');
  await expect(events).toBeVisible();
  // Which reply was refused is read from the run, not typed: of the events the scenario tampers
  // with, the one without which the engine no longer writes this refusal. (`tamper` names the
  // attack, the rule id names the refusal, so the two words differ.)
  const refusedReplies = await page.evaluate(async (ex) => {
    const call = await window.gfEngine();
    const refuses = (events) => call({ op: 'simulate', plan: ex.plan, scenario: { ...ex.scenario, events } })
      .trace.events.some((e) => e.rule === ex.expect.rule && e.kind === ex.expect.kind);
    const all = ex.scenario.events;
    return all.flatMap((e, i) => (e.tamper && !refuses(all.filter((_, j) => j !== i)) ? [i] : []));
  }, data.examples[1]);
  expect(refusedReplies).toHaveLength(1);
  const [forged] = refusedReplies;
  // The card times the refusal where that reply was sent: in its own cycle, not from the first one.
  const { cycle, after } = data.examples[1].scenario.events[forged];
  await expect(page.locator('[data-example="refuses"] [data-when]')).toHaveText(`cycle ${cycle} · +${after}`);
  await events.locator(`[data-event-n="${forged}"]`).uncheck();
  await box.locator('[data-rule-run-button]').click();
  await expect(box.locator('[data-result-differs]')).toBeVisible();
  await expect(box.locator('[data-result-decisions]')).not.toContainText('evidence.rejected.bad_code');
  // Switched on again, the run is the build's once more.
  await events.locator(`[data-event-n="${forged}"]`).check();
  await box.locator('[data-rule-run-button]').click();
  await expect(box.locator('[data-result-same]')).toBeVisible();
  await expect(box.locator('[data-result-decisions]')).toContainText('evidence.rejected.bad_code');
  expect(page.consoleErrors).toEqual([]);
});

// The result tells how the run ended in the words of the example's own card, with the engine's name
// for it beside them: the raw name alone is no answer to a reader, in either language (I0217).
for (const [lang, pages] of [['cs', rulePages.filter((u) => !u.includes('/en/'))], ['en', rulePages.filter((u) => u.includes('/en/'))]]) {
  test(`an unchanged run ends in the words of its card (${lang})`, async ({ page }) => {
    let ran = 0;
    for (const url of pages) {
      await page.goto(url);
      const box = page.locator('[data-rule-run]');
      if (!(await box.count())) continue; // a proposed rule runs nothing
      for (const verdict of ['accepts', 'refuses']) {
        const card = page.locator(`[data-example="${verdict}"] [data-state]`);
        const end = await card.getAttribute('data-state');
        const words = (await card.evaluate((el) => el.lastChild.textContent)).trim();
        expect(words, `${verdict} of ${url}`).not.toBe(end);
        // The cycles of a longer run are told in the page's language too.
        const cycles = page.locator(`[data-example="${verdict}"] [data-cycles]`);
        if (lang === 'cs' && (await cycles.count())) await expect(cycles, url).not.toContainText(/confirmed|missed|cancelled|paused|effected|pending/);
        await box.locator(`[data-pick="${verdict}"]`).check();
        await box.locator('[data-rule-run-button]').click();
        await expect(box.locator('[data-result-same]'), `${verdict} of ${url}`).toBeVisible();
        await expect(box.locator('[data-result-end]'), `${verdict} of ${url}`).toHaveText(words);
        await expect(box.locator('[data-result-state]'), `${verdict} of ${url}`).toHaveText(end);
        await expect(box.locator('[data-result-unmoved]'), `${verdict} of ${url}`).toBeHidden();
        ran += 1;
      }
    }
    expect(ran).toBe(2 * rules.filter((r) => r.status !== 'proposed').length);
    expect(page.consoleErrors).toEqual([]);
  });
}

// On 19 of the 22 examples some event moves neither the decision nor the ending (measured on
// production, 2026-12-18): without a word about it the switch looks broken (I0217).
test('a switched-off event that changes nothing is said to change nothing', async ({ page }) => {
  // The unauthorized plan stops before it reads an event: even the trace is the same.
  await page.goto(`${BASE}pravidla/autorizovana-revize/`);
  const box = page.locator('[data-rule-run]');
  const unmoved = box.locator('[data-result-unmoved]');
  const run = box.locator('[data-rule-run-button]');
  await box.locator('[data-pick="refuses"]').check();
  await box.locator('[data-events-of="1"] [data-event-n="0"]').uncheck();
  await run.click();
  await expect(box.locator('[data-result-same]')).toBeVisible();
  await expect(unmoved).toBeVisible();
  // Elsewhere the trace differs and the decision may stand or fall: the engine says which event does what.
  await page.goto(`${BASE}en/rules/friend-attestation/`);
  const data = JSON.parse(siteText('sim/rule/friend-attestation.json'));
  const kinds = await page.evaluate(async ({ ex, ids }) => {
    const call = await window.gfEngine();
    const told = (events) => {
      const r = call({ op: 'simulate', plan: ex.plan, scenario: { ...ex.scenario, events } });
      const of = (e) => ids.some((x) => x === e.rule || (x.endsWith('.') && e.rule.startsWith(x))) || (e.rule === ex.expect.rule && e.kind === ex.expect.kind);
      return { digest: r.trace.trace_digest, said: JSON.stringify([r.ending, r.trace.events.filter(of).map((e) => [e.kind, e.rule, e.detail])]) };
    };
    const all = ex.scenario.events;
    const full = told(all);
    return all.map((_, i) => {
      const without = told(all.filter((_e, j) => j !== i));
      return without.said !== full.said ? 'moves' : without.digest !== full.digest ? 'still' : 'same';
    });
  }, { ex: data.examples[0], ids: data.engine_rules });
  for (const [kind, shown] of [['still', true], ['moves', false]]) {
    const n = kinds.indexOf(kind);
    expect(n, `${kind}: ${kinds}`).toBeGreaterThanOrEqual(0);
    const event = box.locator(`[data-events-of="0"] [data-event-n="${n}"]`);
    await event.uncheck();
    await run.click();
    await expect(box.locator('[data-result-differs]')).toBeVisible();
    await expect(unmoved).toBeVisible({ visible: shown });
    await event.check();
  }
  expect(page.consoleErrors).toEqual([]);
});

// A result on the screen is the answer to the example and the events the reader sees (I0217).
test('a result goes when the events change, and one that comes late is not shown', async ({ page }) => {
  await page.goto(`${BASE}en/rules/deliberate-confirmation/`);
  const box = page.locator('[data-rule-run]');
  const run = box.locator('[data-rule-run-button]');
  const result = box.locator('[data-rule-result]');
  // The data of the first run is held back, as on a slow line, until the reader has moved on.
  let release;
  const held = new Promise((r) => { release = r; });
  await page.route('**/sim/rule/deliberate-confirmation.json', async (route) => { await held; await route.fallback(); });
  const asked = page.waitForRequest('**/sim/rule/deliberate-confirmation.json');
  await run.click();
  await asked;
  await expect(run).toBeDisabled();
  await box.locator('[data-pick="refuses"]').check();
  release();
  await expect(run).toBeEnabled();
  await expect(result).toBeHidden();
  // Asked again, the example on the screen is answered; switching one of its events off takes the answer away.
  await run.click();
  await expect(result).toBeVisible();
  await box.locator('[data-events-of="1"] [data-event-n]').first().uncheck();
  await expect(result).toBeHidden();
  expect(page.consoleErrors).toEqual([]);
});

test('a plan that never opens a cycle is shown without a time, and a refused proposal says it was refused', async ({ page }) => {
  await page.goto(`${BASE}en/rules/authorized-revision/`);
  await expect(page.locator('[data-example="refuses"] [data-event]')).toHaveText('status · plan.unauthorized');
  await expect(page.locator('[data-example="refuses"] [data-when]')).toHaveCount(0);
  // One rule id both accepts and refuses a policy's proposal: the two titles must differ.
  await page.goto(`${BASE}en/rules/policy-proposes-host-enforces/`);
  await expect(page.locator('[data-example="refuses"] [data-example-link]')).toHaveText('The host refused what the policy proposed');
  await expect(page.locator('[data-example="accepts"] [data-example-link]')).not.toHaveText('The host refused what the policy proposed');
});

test('a rule whose engine does not load says so', async ({ page, context }) => {
  await context.route('**/wasm/gf_wasm.wasm', (r) => r.fulfill({ status: 503, body: '' }));
  await page.goto(`${BASE}pravidla/vedome-potvrzeni/`);
  await page.locator('[data-rule-run-button]').click();
  await expect(page.locator('[data-rule-error]')).toContainText('gf_wasm.wasm: HTTP 503');
  await expect(page.locator('[data-rule-result]')).toBeHidden();
});

// No rule is proposed today, so no page of the site shows this branch of the template. The page is
// built here: the site's own content and templates, with one rule turned into what the generator
// writes for a proposed one (`a_proposed_rule_writes_its_notice_and_nothing_to_run`, xtask).
test('a proposed rule says it has no run and offers none, in both languages', async ({ page, context }) => {
  test.skip(LIVE, 'builds a page that production does not have');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-proposed-'));
  try {
    const site = path.join(dir, 'site');
    // Every static file but the ones a build reads would only be copied to the output.
    const read = ['css', 'js', 'gen'].map((d) => path.join(ROOT, 'site/static', d));
    fs.cpSync(path.join(ROOT, 'site'), site, {
      recursive: true,
      filter: (f) => f !== PUBLIC && (path.dirname(f) !== path.join(ROOT, 'site/static') || read.includes(f)),
    });
    const { slug_cs: cs, slug_en: en } = rules[0];
    const pages = { [`pravidla/${cs}/`]: `pravidla/${cs}.md`, [`en/rules/${en}/`]: `rules/${en}.en.md` };
    for (const file of Object.values(pages)) {
      const f = path.join(site, 'content', file);
      const [, head, body] = /^\+\+\+\n([\s\S]*?)\n\+\+\+\n?([\s\S]*)$/.exec(fs.readFileSync(f, 'utf8'));
      const data = parse(head);
      Object.assign(data.extra, { status: 'proposed', proposed: true });
      for (const key of ['examples', 'examples_data', 'enforced']) delete data.extra[key];
      fs.writeFileSync(f, `+++\n${stringify(data)}\n+++\n${body}`);
    }
    execFileSync('zola', ['--root', site, 'build', '--output-dir', path.join(dir, 'out'), '--base-url', BASE.replace(/\/$/, '')], { stdio: 'pipe' });
    const { words } = parse(fs.readFileSync(path.join(ROOT, 'registry/rules.toml'), 'utf8'));
    for (const [rel, file] of Object.entries(pages)) {
      const html = fs.readFileSync(path.join(dir, 'out', rel, 'index.html'));
      await context.route(BASE + rel, (r) => r.fulfill({ status: 200, contentType: 'text/html; charset=utf-8', body: html }));
      await page.goto(BASE + rel);
      const section = page.locator('[data-rule-examples]');
      await expect(section.locator('[data-proposed]')).toHaveText(words[file.endsWith('.en.md') ? 'en' : 'cs'].proposed);
      await expect(section.locator('[data-proposed]')).toBeVisible();
      await expect(page.locator('[data-example], [data-rule-run], [data-enforced]')).toHaveCount(0);
    }
    expect(page.consoleErrors).toEqual([]);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('every example is the engine\'s: the native CLI reaches the same trace', () => {
  test.skip(!process.env.GF_CLI, 'GF_CLI names the grand-finale binary');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-rule-'));
  const files = fs.readdirSync(path.join(ROOT, 'site/static/sim/rule')).filter((f) => f.endsWith('.json'));
  expect(files.length).toBeGreaterThan(5);
  for (const f of files) {
    const data = JSON.parse(siteText(`sim/rule/${f}`));
    for (const ex of data.examples) {
      const plan = path.join(dir, 'plan.json');
      const scenario = path.join(dir, 'scenario.json');
      fs.writeFileSync(plan, JSON.stringify(ex.plan));
      fs.writeFileSync(scenario, JSON.stringify(ex.scenario));
      const out = JSON.parse(execFileSync(process.env.GF_CLI, ['simulate', scenario, '--plan', plan, '--json'], { encoding: 'utf8', maxBuffer: 1 << 26 }));
      expect(out.trace.trace_digest, `${f} ${ex.verdict}`).toBe(ex.expect.trace_digest);
      expect(out.trace.events.some((e) => e.rule === ex.expect.rule && e.kind === ex.expect.kind), `${f} ${ex.verdict}`).toBe(true);
    }
  }
});
