// The golden path, whole, in each language: the founder of a project walks from the home page to
// their own situation, its simulated story, the same plan in the editor, a mistake and its repair,
// an edit that changes the plan's graph and one that changes how it ends, the export, a clean
// browser that imports it, and the command line that reaches the same digests. Nothing on the way
// leaves the site: no request to another origin but the host's analytics, which carry none of it
// (I0495), and every effect in the trace is simulated.
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { BASE, ROOT, expect, hostAnalytics, reportsNaming, serveBuild, siteText, test } from './fixtures.mjs';

const SCENARIO = 'maintainer-handover';
const PLAN = 'maintainer-founder';
const editor = (page) => page.evaluate(() => {
  const d = window.Alpine.$data(document.getElementById('editor'));
  return JSON.parse(JSON.stringify({ digest: d.report.digest, trace: d.result && d.result.trace }));
});
/** The second line of a node as the canvas draws it. */
const drawn = (page, id) => page.evaluate((n) => document.querySelector('[data-editor=graph] [x-ref=canvas]').__gf.cy.$id(n).data('sub'), id);
const marked = (page, id) => page.evaluate((n) => document.querySelector('[data-editor=graph] [x-ref=canvas]').__gf.cy.$id(n).hasClass('on'), id);
async function set(page, field, value) {
  await page.locator(`[data-field="${field}"]`).fill(value);
  await page.locator(`[data-field="${field}"]`).press('Tab');
}
async function simulate(page, state) {
  await page.locator('[data-editor=sign]').click();
  await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
  await page.locator('[data-editor=simulate]').click();
  await expect(page.locator('[data-editor=state]')).toHaveText(state);
}

for (const [lang, home, audience, index] of [
  ['cs', '', 'pro-koho/spravci-a-zakladatele/', 'pro-koho/'],
  ['en', 'en/', 'en/for/maintainers-and-founders/', 'en/for/'],
]) {
  test(`golden path (${lang}): home, own situation, story, editor, repair, graph, export, clean import, CLI`, async ({ page, browser }, info) => {
    test.slow();
    const words = JSON.parse(siteText(`gen/words.${lang}.json`));
    const foreign = [];
    const reports = [];
    const watch = (p) => p.on('request', (r) => {
      const host = /^(data|blob):/.test(r.url()) ? null : hostAnalytics(r.method(), r.url(), new URL(BASE).origin);
      if (host === 'report') reports.push(r.postData() ?? '');
      else if (!host && !/^(data|blob):/.test(r.url()) && !r.url().startsWith(BASE)) foreign.push(r.url());
    });
    watch(page);

    // The reader finds their own situation from the home page.
    await page.goto(BASE + home);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    await page.locator(`main a[href$="/${index}"]`).first().click();
    await page.locator(`main a[href$="/${audience}"]`).first().click();
    await expect(page).toHaveURL(BASE + audience);
    const template = page.locator(`[data-template="${PLAN}"]`);
    await expect(template.locator('[data-template-persona]')).not.toBeEmpty();
    await expect(template.locator('[data-status=simulated]')).toBeVisible();

    // The story, replayed by the engine in the browser, then the same plan in the editor.
    await template.locator('[data-template-sim]').click();
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match=true]')).toBeVisible();
    await page.goBack();
    await template.locator('[data-template-editor]').click();
    await expect(page).toHaveURL(new RegExp(`\\?template=${SCENARIO}#editor$`));
    await page.locator('#editor').scrollIntoViewIfNeeded();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    await expect(page.locator('[data-editor=scenario]')).toHaveValue(SCENARIO);
    const figure = page.locator('[data-editor=graph] figure');
    await figure.scrollIntoViewIfNeeded();
    await expect(figure).toHaveAttribute('data-dir', /RIGHT|DOWN/);
    // Three days of hold: the maintainer's plan, not the reference plan the page was built with.
    await expect.poll(() => drawn(page, 'release')).toContain('3 d');

    // A mistake: the editor says what is wrong in the reader's language, and where.
    await set(page, 'window.duration', 'P8D');
    const issue = page.locator('[data-issue=bad_span]');
    await expect(issue).toContainText(words.issue_bad_span.replace('{value}', 'P8D'));
    await expect(issue).toContainText(words.nodename_window);
    await expect(issue).toContainText(words.field_duration);
    await expect(page.locator('[data-field="window.duration"]')).toHaveAttribute('aria-invalid', 'true');
    await issue.locator('[data-issue-go]').click();
    await expect(page.locator('[data-field="window.duration"]')).toBeFocused();
    await set(page, 'window.duration', '7d');
    await expect(page.locator('[data-editor=issues]')).toBeHidden();

    // An edit shows in the graph at once; the edited revision is unsigned until it is signed.
    await set(page, 'release.hold', '48h');
    await expect.poll(() => drawn(page, 'release')).toContain('2 d');
    await expect(page.locator('[data-editor=auth]')).toContainText('invalid');
    await simulate(page, 'effected');
    await expect.poll(() => marked(page, 'release')).toBe(true);
    await expect(page.locator('[data-editor=changed]')).toBeHidden();
    const first = await editor(page);
    for (const i of first.trace.intents) expect(i.kind).toMatch(/^simulated_/);

    // Another course: all three contacts must now agree, only two did, so the plan pauses.
    await set(page, 'quorum.threshold', '3');
    await expect.poll(() => marked(page, 'release')).toBe(false);
    await simulate(page, 'paused');
    await expect(page.locator('[data-editor=verdict]')).toContainText(words.story_paused_title);
    await expect(page.locator('[data-editor=changed]')).toContainText('effected');
    await expect.poll(() => marked(page, 'review')).toBe(true);
    expect(await marked(page, 'release')).toBe(false);
    const edited = await editor(page);
    expect(edited.trace.trace_digest).not.toBe(first.trace.trace_digest);
    expect(edited.trace.intents.some((i) => i.kind === 'simulated_release')).toBe(false);

    // Export, then import in a browser that has never seen the site.
    const [download] = await Promise.all([page.waitForEvent('download'), page.locator('[data-editor=export]').click()]);
    const file = info.outputPath(download.suggestedFilename());
    await download.saveAs(file);
    expect(path.basename(file)).toBe(`${PLAN}.plan.json`);
    const clean = await browser.newContext();
    await serveBuild(clean);
    const other = await clean.newPage();
    const faults = [];
    other.on('pageerror', (e) => faults.push(String(e)));
    other.on('console', (m) => m.type() === 'error' && faults.push(m.text()));
    watch(other);
    await other.goto(`${BASE}${lang === 'cs' ? 'simulace' : 'en/simulate'}/#editor`);
    await other.locator('#editor').scrollIntoViewIfNeeded();
    await expect(other.locator('[data-editor=auth]')).toHaveText('valid');
    await other.locator('[data-editor=import]').setInputFiles(file);
    await expect(other.locator('[data-field="quorum.threshold"]')).toHaveValue('3');
    await expect(other.locator('[data-editor=scenario]')).toHaveValue(SCENARIO);
    await other.locator('[data-editor=simulate]').click();
    await expect(other.locator('[data-editor=state]')).toHaveText('paused');
    const imported = await editor(other);
    await clean.close();
    expect(faults, 'the clean browser reports no error').toEqual([]);
    expect(imported.digest, 'the import keeps the plan digest').toBe(edited.digest);
    expect(imported.trace.trace_digest).toBe(edited.trace.trace_digest);

    // The command line replays the exported file to the same result.
    if (process.env.GF_CLI) {
      const run = (...args) => spawnSync(process.env.GF_CLI, args, { encoding: 'utf8', maxBuffer: 1 << 26 });
      expect(run('digest', file).stdout.trim()).toBe(edited.digest);
      const cli = run('simulate', path.join(ROOT, `fixtures/scenarios/${SCENARIO}.scenario.json`), '--plan', file, '--json');
      expect(cli.status, 'the template expected a handover, so the CLI reports the difference').toBe(1);
      const { trace } = JSON.parse(cli.stdout);
      expect(trace.trace_digest).toBe(edited.trace.trace_digest);
      expect(trace.status).toEqual(edited.trace.status);
      expect(trace.events).toEqual(edited.trace.events);
      expect(trace.intents).toEqual(edited.trace.intents);
    }
    expect(foreign, 'nothing is sent to another origin but the host\'s analytics').toEqual([]);
    expect(reportsNaming(reports, [edited.digest, edited.trace.trace_digest]), 'the analytics carry nothing the reader made').toEqual([]);
    expect(page.consoleErrors).toEqual([]);
  });
}
