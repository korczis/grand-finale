// Every browser spec also runs against production, which has no built files to look into: a spec that
// asks `fileFor` says what it does there, or it passes every pull request and refuses the deploy.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const SPECS = new URL('../tests/e2e/', import.meta.url);
/** Whether a spec looks into the build without telling production apart. */
const blind = (code) => /\bfileFor\(/.test(code) && !/\bLIVE\b/.test(code);

test('a spec that looks into the build tells production apart', () => {
  const specs = fs.readdirSync(SPECS).filter((f) => f.endsWith('.spec.mjs'));
  assert.ok(specs.length > 20, String(specs.length));
  assert.deepEqual(specs.filter((f) => blind(fs.readFileSync(new URL(f, SPECS), 'utf8'))), []);
});

test('one that does not is found', () => {
  assert.ok(blind('expect(fileFor(href)).not.toBeNull();'));
  assert.ok(!blind('if (!LIVE) expect(fileFor(href)).not.toBeNull();'));
  assert.ok(!blind('expect(isPage(href)).toBe(true);'));
});
