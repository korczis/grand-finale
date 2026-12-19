// Two people, one path (I0201, I0206): someone who will be out of contact for a while, and a rider
// who is expected back after a Saturday ride. In each language the reader starts on the home page,
// reads the story, plays it, opens the plan in the editor, changes one time, simulates, exports,
// imports the file in a clean browser and replays it on the command line. The second person uses
// nothing the first one does not: the same registry, editor and engine. Klára's plan has no effect
// at all; Jonas's may only ever plan one simulated notice. Ids and texts come from the generated files.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { BASE, ROOT, expect, serveBuild, siteText, test } from './fixtures.mjs';

const TEMPLATES = JSON.parse(siteText('sim/templates.json')).templates;
const GUIDE = fs.readFileSync(path.join(ROOT, 'docs/wiki/One-Plan-in-Browser-and-CLI.md'), 'utf8');
/** One edit per person: the field, the section of the overview that must follow it, what the
 * section says before and after, and how the run then ends. `effects` is every planned effect
 * beyond the challenge and the request to the plan's people. */
const PEOPLE = [
  {
    who: 'the first person', template: 'away-for-a-while', field: 'friends.duration', from: '3d', to: '5d', section: 'people',
    says: { cs: ['Plán se zeptá těchto lidí: Lenka, Ondra, Hana.', 'Stačí, aby jeden z nich podepsal, že tě zastihl'], en: ['The plan asks these people: Lenka, Ondra, Hana.', 'It is enough that one of them signs that they reached you'] },
    then: { cs: 'Na odpověď mají 5 dní.', en: 'They have 5 days to answer.' },
    state: 'awaiting', result: 'confirmed', effects: [],
  },
  {
    who: 'the rider', template: 'motorcycle-ride', field: 'window.duration', from: '3h', to: '2h', section: 'answer',
    says: { cs: ['Odpověz kódem z výzvy: SMS.', 'Na odpověď máš 3 hodiny.'], en: ['Answer with the code from the challenge: SMS.', 'You have 3 hours to answer.'] },
    then: { cs: 'Na odpověď máš 2 hodiny.', en: 'You have 2 hours to answer.' },
    state: 'effected', result: 'effected', effects: ['simulated_safety_notice'],
  },
].map((p) => ({ ...p, template: TEMPLATES.find((t) => t.id === p.template) }));
const scenarioOf = (template) => template.fixture.replace(/^sim\/|\.json$/g, '');
const editor = (page) => page.evaluate(() => {
  const d = window.Alpine.$data(document.getElementById('editor'));
  return JSON.parse(JSON.stringify({ digest: d.report.digest, trace: d.result && d.result.trace }));
});
const effects = (trace) => trace.intents.map((i) => i.kind).filter((k) => !['simulated_challenge', 'simulated_escalation_notice'].includes(k));

test('her plan has no effect, no document and no recipient', () => {
  const { plan } = JSON.parse(siteText(`sim/${scenarioOf(PEOPLE[0].template)}.json`));
  expect(plan.nodes.map((n) => n.spec.type)).not.toContain('action');
  expect([plan.documents, plan.recipients]).toEqual([[], []]);
  expect(plan.nodes.find((n) => n.spec.type === 'attestation').spec.contact_threshold).toBe(1);
});

test('his plan may only prepare a notice that names no cause', () => {
  const { plan } = JSON.parse(siteText(`sim/${scenarioOf(PEOPLE[1].template)}.json`));
  const actions = plan.nodes.filter((n) => n.spec.type === 'action').map((n) => n.spec.effect);
  expect(actions.map((e) => e.type)).toEqual(['safety_notice', 'safety_notice']);
  expect(plan.documents).toEqual([]);
});

for (const person of PEOPLE) for (const [lang, home] of [['cs', ''], ['en', 'en/']]) {
  const { template: shown, field, from, to } = person;
  const scenario = scenarioOf(shown);
  test(`${person.who} (${lang}): home, the story, the plan, one changed time, export, clean import, CLI`, async ({ page, browser }, info) => {
    test.slow();
    await page.goto(BASE + home);
    const card = page.locator(`#stories [data-persona="${shown.audience}"]`);
    // The first person leads the home page; everyone else has a card below.
    if (person === PEOPLE[0]) await expect(page.locator('#stories [data-persona]').first()).toHaveAttribute('data-persona', shown.audience);
    await card.locator('[data-read-story]').click();
    const template = page.locator(`[data-template="${shown.id}"]`);
    await expect(template.locator('[data-template-persona]')).toHaveText(shown.persona[lang]);

    // The story, replayed by the engine in the browser.
    await template.locator('[data-template-sim]').click();
    await page.locator('[data-run]').click();
    await expect(page.locator('[data-match=true]')).toBeVisible();
    await page.goBack();

    // The same plan in the editor, with one time changed.
    await template.locator('[data-template-editor]').click();
    await expect(page).toHaveURL(new RegExp(`\\?template=${scenario}#editor$`));
    await page.locator('#editor').scrollIntoViewIfNeeded();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    const input = (p) => p.locator(`[data-field="${field}"]`);
    await expect(input(page)).toHaveValue(from);
    const before = await editor(page);
    // Before anything runs, the page says what the plan does, and the sentence follows the edit.
    const said = () => page.locator(`[data-words=${person.section}] [data-words-text]`).allTextContents().then((l) => l.join(' '));
    for (const text of person.says[lang]) expect(await said()).toContain(text);
    expect(await said()).not.toContain(person.then[lang]);
    await input(page).fill(to);
    await input(page).press('Tab');
    await expect(page.locator('[data-editor=auth]')).toContainText('invalid');
    await expect.poll(said).toContain(person.then[lang]);
    await page.locator('[data-editor=sign]').click();
    await expect(page.locator('[data-editor=auth]')).toHaveText('valid');
    await page.locator('[data-editor=simulate]').click();
    await expect(page.locator('[data-editor=state]')).toHaveText(person.state);
    // The state is said in the reader's language; the engine's own English stands apart, named as such.
    const words = JSON.parse(siteText(`gen/words.${lang}.json`));
    await expect(page.locator('[data-editor=state-said]')).toHaveText(words[`state_${person.state}`]);
    await expect(page.locator('[data-editor=reason]')).toHaveAttribute('lang', 'en');
    await expect(page.locator('[data-editor=reason]')).not.toBeEmpty();
    // She was reached and the cycle closed, so the page may not say that nothing has happened.
    if (person === PEOPLE[0]) await expect(page.locator('[data-editor=verdict]')).toHaveText(lang === 'cs' ? 'Uzavřeno. Kontakt je potvrzený a cyklus se uzavřel.' : 'Closed. Contact is confirmed and the cycle has closed.');
    const edited = await editor(page);
    expect(edited.digest).not.toBe(before.digest);
    // The wiki page that walks a reader through these steps prints both digests.
    for (const digest of [edited.digest, edited.trace.trace_digest]) expect(GUIDE).toContain(digest);
    await expect(page.locator('[data-editor=digest]')).toHaveText(edited.trace.trace_digest);
    expect(edited.trace.cycles[0].result).toBe(person.result);
    expect(effects(edited.trace)).toEqual(person.effects);

    const [download] = await Promise.all([page.waitForEvent('download'), page.locator('[data-editor=export]').click()]);
    const file = info.outputPath(download.suggestedFilename());
    await download.saveAs(file);
    expect(path.basename(file)).toBe(`${shown.plan}.plan.json`);
    const clean = await browser.newContext();
    await serveBuild(clean);
    const other = await clean.newPage();
    await other.goto(`${BASE}${lang === 'cs' ? 'simulace' : 'en/simulate'}/#editor`);
    await other.locator('#editor').scrollIntoViewIfNeeded();
    await expect(other.locator('[data-editor=auth]')).toHaveText('valid');
    await other.locator('[data-editor=import]').setInputFiles(file);
    await expect(input(other)).toHaveValue(to);
    await other.locator('[data-editor=simulate]').click();
    await expect(other.locator('[data-editor=state]')).toHaveText(person.state);
    const imported = await editor(other);
    await clean.close();
    expect(imported.digest).toBe(edited.digest);
    expect(imported.trace.trace_digest).toBe(edited.trace.trace_digest);

    if (process.env.GF_CLI) {
      const run = spawnSync(process.env.GF_CLI, ['simulate', path.join(ROOT, `fixtures/scenarios/${scenario}.scenario.json`), '--plan', file, '--json'], { encoding: 'utf8', maxBuffer: 1 << 26 });
      const { trace } = JSON.parse(run.stdout);
      expect(trace.trace_digest).toBe(edited.trace.trace_digest);
      expect(trace.plan_digest).toBe(edited.digest);
      expect(effects(trace)).toEqual(person.effects);
    }
  });
}
