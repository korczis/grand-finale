// The first person (I0201): someone who will be out of contact for a while and wants a person they
// trust to get in touch. In each language the reader starts on the home page, reads her story,
// plays it, opens her plan in the editor, gives her people more time, simulates, exports, imports
// the file in a clean browser and replays it on the command line. The plan has no effect at all,
// so no trace on the way may hold one. Ids and texts come from the generated files.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, expect, serveBuild, siteText, test } from './fixtures.mjs';

const TEMPLATE = JSON.parse(siteText('sim/templates.json')).templates.find((t) => t.id === 'away-for-a-while');
const GUIDE = fs.readFileSync(path.join(ROOT, 'docs/wiki/One-Plan-in-Browser-and-CLI.md'), 'utf8');
const SCENARIO = TEMPLATE.fixture.replace(/^sim\/|\.json$/g, '');
const editor = (page) => page.evaluate(() => {
  const d = window.Alpine.$data(document.getElementById('editor'));
  return JSON.parse(JSON.stringify({ digest: d.report.digest, trace: d.result && d.result.trace }));
});
/** What the plan did beyond the challenge and the request to her people: nothing is the only right
 * answer. */
const effects = (trace) => trace.intents.filter((i) => !['simulated_challenge', 'simulated_escalation_notice'].includes(i.kind));

test('her plan has no effect, no document and no recipient', () => {
  const { plan } = JSON.parse(siteText(`sim/${SCENARIO}.json`));
  expect(plan.nodes.map((n) => n.spec.type)).not.toContain('action');
  expect([plan.documents, plan.recipients]).toEqual([[], []]);
  expect(plan.nodes.find((n) => n.spec.type === 'attestation').spec.contact_threshold).toBe(1);
});

for (const [lang, home] of [['cs', ''], ['en', 'en/']]) {
  test(`the first person (${lang}): home, her story, her plan, more time, export, clean import, CLI`, async ({ page, browser }, info) => {
    test.slow();
    await page.goto(BASE + home);
    const featured = page.locator('#stories [data-persona]').first();
    await expect(featured).toHaveAttribute('data-persona', TEMPLATE.audience);
    await featured.locator('a').last().click();
    const template = page.locator(`[data-template="${TEMPLATE.id}"]`);
    await expect(template.locator('[data-template-persona]')).toHaveText(TEMPLATE.persona[lang]);

    // Her story, replayed by the engine in the browser.
    await template.locator('[data-template-sim]').click();
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match=true]')).toBeVisible();
    await page.goBack();

    // The same plan in the editor: her people get five days instead of three.
    await template.locator('[data-template-editor]').click();
    await expect(page).toHaveURL(new RegExp(`\\?template=${SCENARIO}#editor$`));
    await page.locator('#editor').scrollIntoViewIfNeeded();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    await expect(page.locator('[data-field="friends.duration"]')).toHaveValue('3d');
    const before = await editor(page);
    // Before anything runs, the page says what her plan does, and the sentence follows the edit.
    const said = (section) => page.locator(`[data-words=${section}] [data-words-text]`).allTextContents().then((l) => l.join(' '));
    const [asks, longer, reached] = lang === 'cs'
      ? ['Plán se zeptá těchto lidí: Lenka, Ondra, Hana.', 'Na odpověď mají 5 dní.', 'Stačí, aby jeden z nich podepsal, že tě zastihl']
      : ['The plan asks these people: Lenka, Ondra, Hana.', 'They have 5 days to answer.', 'It is enough that one of them signs that they reached you'];
    expect(await said('people')).toContain(asks);
    expect(await said('people')).toContain(reached);
    expect(await said('people')).not.toContain(longer);
    await page.locator('[data-field="friends.duration"]').fill('5d');
    await page.locator('[data-field="friends.duration"]').press('Tab');
    await expect(page.locator('[data-editor=auth]')).toContainText('invalid');
    await expect.poll(() => said('people')).toContain(longer);
    await page.locator('[data-editor=sign]').click();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    await page.locator('[data-editor=simulate]').click();
    await expect(page.locator('[data-editor=state]')).toHaveText('awaiting');
    // She was reached and the cycle closed, so the page may not say that nothing has happened.
    await expect(page.locator('[data-editor=verdict]')).toHaveText(lang === 'cs' ? 'Uzavřeno. Kontakt je potvrzený a cyklus se uzavřel.' : 'Closed. Contact is confirmed and the cycle has closed.');
    const edited = await editor(page);
    expect(edited.digest).not.toBe(before.digest);
    // The wiki page that walks a reader through these steps prints both digests.
    for (const digest of [edited.digest, edited.trace.trace_digest]) expect(GUIDE).toContain(digest);
    await expect(page.locator('[data-editor=digest]')).toHaveText(edited.trace.trace_digest);
    expect(edited.trace.cycles[0].result).toBe('confirmed');
    expect(effects(edited.trace)).toEqual([]);

    const [download] = await Promise.all([page.waitForEvent('download'), page.locator('[data-editor=export]').click()]);
    const file = info.outputPath(download.suggestedFilename());
    await download.saveAs(file);
    expect(path.basename(file)).toBe(`${TEMPLATE.plan}.plan.json`);
    const clean = await browser.newContext();
    await serveBuild(clean);
    const other = await clean.newPage();
    await other.goto(`${BASE}${lang === 'cs' ? 'simulace' : 'en/simulate'}/#editor`);
    await other.locator('#editor').scrollIntoViewIfNeeded();
    await expect(other.locator('[data-editor=auth]')).toHaveText('valid');
    await other.locator('[data-editor=import]').setInputFiles(file);
    await expect(other.locator('[data-field="friends.duration"]')).toHaveValue('5d');
    await other.locator('[data-editor=simulate]').click();
    await expect(other.locator('[data-editor=state]')).toHaveText('awaiting');
    const imported = await editor(other);
    await clean.close();
    expect(imported.digest).toBe(edited.digest);
    expect(imported.trace.trace_digest).toBe(edited.trace.trace_digest);

    if (process.env.GF_CLI) {
      const run = spawnSync(process.env.GF_CLI, ['simulate', path.join(ROOT, `fixtures/scenarios/${SCENARIO}.scenario.json`), '--plan', file, '--json'], { encoding: 'utf8', maxBuffer: 1 << 26 });
      const { trace } = JSON.parse(run.stdout);
      expect(trace.trace_digest).toBe(edited.trace.trace_digest);
      expect(trace.plan_digest).toBe(edited.digest);
      expect(effects(trace)).toEqual([]);
    }
  });
}
