// The verification pages (ADR 0021, xtask/src/verification_site.rs) in a real browser: the state
// the deployed build is in, then every state a build can be in, from scripts/verification-states.mjs
// (built in coverage-setup.mjs): a measured fixture run with a test of every outcome (passed,
// failed, passed after retry, skipped, not run), a report of another commit (named, never shown as
// this build's result) and no report ("not measured", never 100 %). The run's filter keeps its
// state in the URL; every link to code is pinned to the tested commit; nothing scrolls sideways.
// @covers verification
import fs from 'node:fs';
import path from 'node:path';
import { OUT, OTHER, TESTED } from '../../scripts/verification-states.mjs';
import { BASE, LIVE, expect, fileFor, siteText, test } from './fixtures.mjs';

const OVERVIEW = { cs: 'overeni/', en: 'en/verification/' };
const RUN = { cs: 'overeni/beh/', en: 'en/verification/run/' };
const COVERAGE = { cs: 'overeni/pokryti/', en: 'en/verification/coverage/' };
const FAILED = 'gf-engine-semantics-every-fixture-scenario-meets-its-expectation/';
const EVAL = 'crates-gf-engine-src-eval-rs/';
const PINNED = `/blob/${TESTED}/`;

/** Serves `state`'s build in place of the deployed one. */
async function serve(page, state) {
  const root = path.join(OUT, state, 'public');
  await page.route(`${BASE}**`, (route) => {
    const f = fileFor(route.request().url(), root);
    if (!f) return route.fulfill({ status: 404, contentType: 'text/html', body: fs.readFileSync(path.join(root, '404.html')) });
    const type = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml' }[path.extname(f)];
    return route.fulfill({ status: 200, contentType: type || 'application/octet-stream', body: fs.readFileSync(f) });
  });
}

/** Nothing on the page is wider than the window. */
async function fits(page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
}

test('the deployed build says which state it is in, the same in both languages', async ({ page }) => {
  const state = (lang) => siteText(`${OVERVIEW[lang]}index.html`).match(/data-verification-state="([a-z]+)"/)?.[1];
  expect(['none', 'mismatch', 'measured']).toContain(state('cs'));
  expect(state('en')).toBe(state('cs'));
  await page.goto(`${BASE}${OVERVIEW.en}`);
  await expect(page.locator(`[data-verification-state="${state('en')}"]`)).toBeVisible();
  await expect(page.locator('link[rel="alternate"][type="application/json"][href$="verification/status.json"]')).toHaveCount(1);
  // A ratio nobody measured never reads 100 %.
  await expect(page.locator('[data-ratio="branches"]:not([data-not-measured])')).toHaveCount(0);
  expect(page.consoleErrors).toEqual([]);
});

test.describe('every state a build can be in', () => {
  test.skip(LIVE, 'production shows the one state it was built in');

  for (const lang of ['cs', 'en']) {
    test(`no report: "not measured", never passed (${lang})`, async ({ page }) => {
      await serve(page, 'none');
      await page.goto(`${BASE}${OVERVIEW[lang]}`);
      await expect(page.locator('[data-verification-none]')).toBeVisible();
      await expect(page.locator('[data-verification-summary]')).toHaveCount(0);
      const rules = page.locator('[data-rule]');
      expect(await rules.count()).toBeGreaterThan(10);
      await expect(page.locator('[data-rule-outcome]:not([data-rule-outcome="not_measured"])')).toHaveCount(0);
      await expect(page.locator('[data-verification-outcome="passed"]')).toHaveCount(0);
      // No ratio is drawn as measured; the text that says nothing is 100 % is no figure.
      await expect(page.locator('[data-ratio]:not([data-not-measured])')).toHaveCount(0);
      const answer = await page.goto(`${BASE}${RUN[lang]}`);
      expect(answer.status()).toBe(404);
    });

    test(`a report of another commit is named and not shown (${lang})`, async ({ page }) => {
      await serve(page, 'mismatch');
      await page.goto(`${BASE}${OVERVIEW[lang]}`);
      const box = page.locator('[data-verification-mismatch]');
      await expect(box).toBeVisible();
      await expect(box.locator(`[data-tested-sha="${TESTED}"]`)).toHaveText(TESTED.slice(0, 7));
      await expect(box.locator(`[data-built-sha="${OTHER}"]`)).toHaveText(OTHER.slice(0, 7));
      await expect(page.locator('[data-verification-summary], [data-verification-counts]')).toHaveCount(0);
      await expect(page.locator('[data-rule-outcome="failed"], [data-rule-outcome="passed"]')).toHaveCount(0);
      expect((await page.goto(`${BASE}${RUN[lang]}${FAILED}`)).status()).toBe(404);
    });
  }

  test('a measured run: its outcome, figures, gaps and the tests that did not pass first time', async ({ page }) => {
    await serve(page, 'measured');
    await page.goto(`${BASE}${OVERVIEW.en}`);
    const summary = page.locator('[data-verification-summary]');
    await expect(summary.locator('h2 [data-verification-outcome="failed"]')).toHaveText('failed');
    await expect(summary.locator(`a[data-tested-sha="${TESTED}"]`)).toHaveAttribute('href', `https://github.com/korczis/grand-finale/commit/${TESTED}`);
    await expect(summary.locator('[data-run-url]')).toHaveAttribute('href', 'https://github.com/korczis/grand-finale/actions/runs/7');
    const counts = page.locator('[data-verification-counts]');
    for (const [code, n] of [['passed', 2], ['failed', 1], ['passed_after_retry', 1], ['skipped', 1], ['not_run', 1]]) {
      await expect(counts.locator(`tr[data-count="${code}"] td`)).toHaveText(String(n));
      await expect(counts.locator(`[data-bar="${code}"] rect`)).toHaveCount(1);
    }
    await expect(counts.locator('[data-count-total]')).toHaveText('6');
    // Lines were measured; branches and functions were not, and say why.
    const coverage = page.locator('[data-verification-coverage]');
    await expect(coverage.locator('tr[data-ratio="lines"]')).toContainText('66.7 %');
    for (const part of ['branches', 'functions', 'regions']) {
      await expect(coverage.locator(`tr[data-ratio="${part}"][data-not-measured]`)).toContainText('not measured');
    }
    await expect(coverage.locator('[data-bar="branches"] text').last()).toHaveText('not measured');
    const parts = page.locator('[data-verification-parts]');
    await expect(parts.locator('[data-part="branches"][data-part-state="not_measured"]')).toContainText('not 100 %');
    await expect(parts.locator('[data-part="browser"]')).toContainText('Playwright');
    await expect(parts.locator('[data-part="functions"][data-part-state="not_measured"]')).toContainText('LLVM JSON');
    await expect(page.locator('[data-attention]')).toHaveCount(3);
    await expect(page.locator('[data-rule="activity-is-not-confirmation"]')).toHaveAttribute('data-rule-outcome', 'failed');
    // Every rule names the fixture's failed scenario test, so every rule reads failed. An invariant
    // whose declared tests no result of this run matches reads missing, never passed.
    await expect(page.locator('[data-rule-outcome]:not([data-rule-outcome="failed"])')).toHaveCount(0);
    await expect(page.locator('[data-invariant-outcome="missing"]').first()).toBeVisible();
    await expect(page.locator('[data-invariant-outcome="passed"]')).toHaveCount(0);

    // The failed test: its message, its line at the tested commit, the rules it backs.
    await page.keepCoverage();
    await page.locator('[data-attention="failed"] a').click();
    await expect(page).toHaveURL(`${BASE}${RUN.en}${FAILED}`);
    await expect(page.locator('[data-verification-test="failed"]')).toBeVisible();
    await expect(page.locator('[data-test-message]')).toContainText('expected paused');
    const source = page.locator('[data-pinned-source]');
    await expect(source).toHaveAttribute('href', new RegExp(`${PINNED}crates/gf-engine/tests/semantics\\.rs#L\\d+$`));
    await expect(page.locator('[data-backs-rule="activity-is-not-confirmation"]')).toBeVisible();
    await expect(page.locator('a[rel="next"]')).toBeVisible();
    await page.keepCoverage();
    await page.locator('[data-file-page]').click();
    await expect(page).toHaveURL(`${BASE}${COVERAGE.en}crates-gf-engine-tests-semantics-rs/`);
    await expect(page.locator('[data-missed-none]')).toBeVisible();
  });

  test('the run lists every test, filtered by outcome and name, the filter kept in the URL', async ({ page }) => {
    await serve(page, 'measured');
    await page.goto(`${BASE}${RUN.cs}`);
    const rows = page.locator('[data-test-row]');
    const visible = page.locator('[data-test-row]:visible');
    await expect(rows).toHaveCount(6);
    await expect(page.locator('[data-shown]')).toHaveText('6');
    await page.locator('[data-filter-outcome="failed"]').click();
    await expect(visible).toHaveCount(1);
    await expect(page.locator('[data-filter-outcome="failed"]')).toHaveAttribute('aria-pressed', 'true');
    expect(new URL(page.url()).searchParams.get('outcome')).toBe('failed');
    await page.locator('[data-filter-outcome=""]').click();
    await expect(visible).toHaveCount(6);
    expect(new URL(page.url()).searchParams.has('outcome')).toBe(false);
    // The name cut in the table is searched whole: three tests end in "after the window" or hold it.
    await page.locator('#test-filter').fill('window');
    await expect(visible).toHaveCount(3);
    expect(new URL(page.url()).searchParams.get('q')).toBe('window');
    await page.locator('#test-filter').fill('nothing like this');
    await expect(page.locator('[data-filter-none]')).toBeVisible();
    // A link with a filter opens filtered; an outcome the page does not offer is ignored.
    await page.goto(`${BASE}${RUN.cs}?outcome=skipped&q=report`);
    await expect(visible).toHaveCount(1);
    await expect(visible.locator('[data-verification-outcome="skipped"]')).toHaveCount(1);
    await expect(page.locator('#test-filter')).toHaveValue('report');
    await page.goto(`${BASE}${RUN.cs}?outcome=bogus`);
    await expect(visible).toHaveCount(6);
    await expect(page.locator('[data-filter-outcome=""]')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('[data-part="doctests"]')).toBeVisible();
    await expect(page.locator('[data-verification-environment]')).toContainText('rustc (fixture)');
    expect(page.consoleErrors).toEqual([]);
  });

  test('without JavaScript the run lists every test', async ({ browser }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    await serve(page, 'measured');
    await page.goto(`${BASE}${RUN.en}`);
    await expect(page.locator('[data-test-row]:visible')).toHaveCount(6);
    await context.close();
  });

  test('the coverage and a file: totals, gaps pinned to the tested lines, its tests', async ({ page }) => {
    await serve(page, 'measured');
    await page.goto(`${BASE}${COVERAGE.en}`);
    await expect(page.locator('[data-verification-totals] tr[data-ratio="branches"][data-not-measured]')).toBeVisible();
    await expect(page.locator('[data-package="crates/gf-engine"]')).toContainText('66.7 %');
    await expect(page.locator('[data-file-row]')).toHaveCount(2);
    await page.locator('#file-filter').fill('eval');
    await expect(page.locator('[data-file-row]:visible')).toHaveCount(1);
    await page.keepCoverage();
    await page.locator('[data-file-row]:visible a').click();
    await expect(page).toHaveURL(`${BASE}${COVERAGE.en}${EVAL}`);
    await expect(page.locator('[data-pinned-source]')).toHaveAttribute('href', `https://github.com/korczis/grand-finale${PINNED}crates/gf-engine/src/eval.rs`);
    await expect(page.locator('[data-stretch="missed"]')).toHaveCount(1);
    const missed = page.locator('[data-missed] a');
    await expect(missed).toHaveCount(1);
    await expect(missed).toHaveAttribute('href', `https://github.com/korczis/grand-finale${PINNED}crates/gf-engine/src/eval.rs#L3`);
    await expect(missed).toHaveText(/lines 3–4/);
    await expect(page.locator('[data-ratio="lines"]')).toContainText('60.0 %');
  });

  for (const width of [320, 390, 768, 1440]) {
    test(`every kind of verification page fits ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await serve(page, 'measured');
      for (const at of [OVERVIEW.cs, RUN.cs, `${RUN.en}${FAILED}`, COVERAGE.cs, `${COVERAGE.en}${EVAL}`]) {
        await page.goto(`${BASE}${at}`);
        await fits(page);
      }
      await serve(page, 'mismatch');
      await page.goto(`${BASE}${OVERVIEW.en}`);
      await fits(page);
    });
  }

  test.describe('the verification of this behaviour, on rule and scenario pages', () => {
    const RULE = { cs: 'pravidla/aktivita-neni-potvrzeni/', en: 'en/rules/activity-is-not-confirmation/' };
    const CASE = 'en/use-cases/activity-is-not-proof/';
    const SIM = 'en/simulate/activity-is-not-proof/';

    test('without a report of this commit no behaviour reads as tested', async ({ page }) => {
      for (const [state, mark] of [['none', 'not-measured'], ['mismatch', 'mismatch']]) {
        await serve(page, state);
        for (const at of [RULE.cs, CASE, SIM]) {
          await page.goto(`${BASE}${at}`);
          const block = page.locator(`[data-behaviour-verification="${state}"]`);
          await expect(block.locator(`[data-behaviour-${mark}]`)).toBeVisible();
          await expect(block.locator('[data-verification-outcome="passed"], [data-behaviour-tests]')).toHaveCount(0);
          await expect(block.locator('[data-behaviour-overview]')).toHaveAttribute('href', /\/(overeni|en\/verification)\/$/);
        }
      }
    });

    test('a measured rule: its tests, revision, pinned code, simulations; unmatched is missing', async ({ page }) => {
      await serve(page, 'measured');
      await page.goto(`${BASE}${RULE.en}`);
      const block = page.locator('[data-behaviour-verification="measured"]');
      await expect(block.locator('h2 [data-verification-outcome="failed"]')).toBeVisible();
      await expect(block.locator(`[data-tested-sha="${TESTED}"]`)).toBeVisible();
      await expect(block.locator('[data-behaviour-environment]')).toContainText('rustc (fixture)');
      await expect(block.locator('[data-behaviour-source]')).toHaveAttribute('href', `https://github.com/korczis/grand-finale${PINNED}crates/gf-engine/src/eval.rs`);
      await expect(block.locator('[data-behaviour-simulation]').first()).toBeVisible();
      // A whole test file is counted by outcome and opens the run filtered to its binary.
      const many = block.locator('[data-declared-many]');
      if (await many.count()) await expect(many.first().locator('[data-declared-run]')).toHaveAttribute('href', /\?q=/);
      await page.keepCoverage();
      await block.locator('[data-behaviour-test="failed"]').first().click();
      await expect(page).toHaveURL(`${BASE}${RUN.en}${FAILED}`);
      // A rule whose declared test the run never held reads missing, never passed.
      await page.goto(`${BASE}en/rules/`);
      const rules = await page.locator('main a[href*="/en/rules/"]').evaluateAll((as) => [...new Set(as.map((a) => a.getAttribute('href')))]);
      let unmatched = 0;
      for (const href of rules.filter((h) => !h.endsWith('/en/rules/'))) {
        await page.goto(href);
        const found = page.locator('[data-declared-unmatched]');
        if (await found.count()) {
          unmatched += 1;
          await expect(found.first().locator('xpath=ancestor::li[1]')).toHaveAttribute('data-declared-outcome', 'missing');
        }
      }
      expect(unmatched).toBeGreaterThan(0);
    });

    test('a measured use case and its simulation show the same verification', async ({ page }) => {
      await serve(page, 'measured');
      const seen = [];
      for (const at of [CASE, SIM]) {
        await page.goto(`${BASE}${at}`);
        const block = page.locator('[data-behaviour-verification="measured"]');
        await expect(block.locator('[data-behaviour-tests] > li').first()).toBeVisible();
        seen.push(await block.locator('[data-behaviour-tests] > li').evaluateAll((li) => li.map((l) => `${l.dataset.declared} ${l.dataset.declaredOutcome}`)));
      }
      expect(seen[1]).toEqual(seen[0]);
      expect(seen[0].length).toBeGreaterThan(0);
    });

    for (const width of [320, 390]) {
      test(`the block fits ${width} px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        await serve(page, 'measured');
        for (const at of [RULE.cs, RULE.en, CASE, SIM]) {
          await page.goto(`${BASE}${at}`);
          await fits(page);
        }
      });
    }
  });
});
