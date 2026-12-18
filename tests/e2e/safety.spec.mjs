// Safety sessions (I0119): a motorcycle ride and a walk home are replayed by the engine in the
// browser. Every recorded case gives the result the command line prints for the same files, and
// a session that was changed after it was signed raises nothing.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { BASE, expect, ROOT, test } from './fixtures.mjs';

const DIR = path.join(ROOT, 'fixtures/safety');
const read = (f) => JSON.parse(readFileSync(path.join(DIR, f), 'utf8'));
const SESSIONS = readdirSync(DIR).filter((f) => f.endsWith('.session.json')).map((f) => f.replace('.session.json', ''));
const cases = (s) => readdirSync(path.join(DIR, s)).filter((f) => f.endsWith('.scenario.json')).map((f) => f.replace('.scenario.json', ''));
const replay = (page, session, scenario) => page.evaluate(async (request) => (await window.gfEngine())(request), { op: 'safety_simulate', session, scenario });

test('the ride and the walk home have recorded cases', () => {
  for (const s of ['motorcycle-ride', 'walk-home']) expect(cases(s).length, s).toBeGreaterThan(5);
});

for (const s of SESSIONS) {
  test(`every case of ${s} is the same in the browser and on the command line`, async ({ page }) => {
    await page.goto(`${BASE}en/simulate/`);
    for (const id of cases(s)) {
      const run = await replay(page, read(`${s}.session.json`), read(`${s}/${id}.scenario.json`));
      expect(run.trace, id).toEqual(read(`${s}/${id}.trace.json`));
      expect(run.failures, id).toEqual([]);
      expect(run.trace_digest, id).toMatch(/^sha256:[0-9a-f]{64}$/);
      if (process.env.GF_CLI) {
        const out = execFileSync(process.env.GF_CLI, ['safety', 'simulate', path.join(DIR, s, `${id}.scenario.json`), '--json'], { encoding: 'utf8' });
        expect(run, id).toEqual(JSON.parse(out));
      }
    }
    expect(page.consoleErrors).toEqual([]);
  });
}

test('a ride whose route was changed after it was signed raises nothing', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/`);
  const session = read('motorcycle-ride.session.json');
  session.geofences[0].half_width_m = 100000;
  const { trace, failures } = await replay(page, session, read('motorcycle-ride/route-deviation.scenario.json'));
  expect([trace.phase, trace.alerts, trace.events.map((e) => e.rule)]).toEqual(['draft', [], ['session.draft']]);
  expect(failures.length).toBeGreaterThan(0);
});
