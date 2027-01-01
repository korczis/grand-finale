// Every job that runs the Playwright suite builds the engine it compares the views with and
// names it in GF_CLI (I0208). tests/e2e/views.spec.mjs runs the command line next to each
// view; a job without it failed 30 tests on production (pages run 50268766291, 9b495a9:
// "spawnSync target/debug/grand-finale ENOENT").
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const WORKFLOW = fileURLToPath(new URL('../.github/workflows/pages.yml', import.meta.url));

/** The jobs of a workflow, each as the text of its steps, keyed by job id. */
export function jobs(yaml) {
  const body = yaml.split(/^jobs:\s*$/m)[1] ?? '';
  const out = {};
  for (const part of body.split(/^ {2}(?=[A-Za-z0-9_-]+:\s*$)/m)) {
    const id = part.match(/^([A-Za-z0-9_-]+):\s*$/m);
    if (id) out[id[1]] = part;
  }
  return out;
}

/** Each job that runs the suite and does not build the engine or name it, with why. */
export function unarmed(yaml) {
  const found = [];
  for (const [id, text] of Object.entries(jobs(yaml))) {
    for (const line of text.split('\n')) {
      // The suite runs by its npm script, or through cargo xtask verify's browser step, which runs it.
      if (!/npm run test:e2e\b|xtask verify run\b(?:.*\bbrowser\b|(?!.*--step))/.test(line)) continue;
      if (!/GF_CLI=/.test(line)) found.push(`${id}: runs the suite without GF_CLI`);
      else if (!/cargo build[^\n]*-p gf-cli/.test(text)) found.push(`${id}: names GF_CLI and builds no gf-cli`);
    }
  }
  return found;
}

test('every job that runs the suite builds the engine and names it', () => {
  assert.deepEqual(unarmed(readFileSync(WORKFLOW, 'utf8')), []);
});

test('a job that runs the suite without the engine is named', () => {
  const yaml = [
    'jobs:',
    '  site:',
    '    steps:',
    '      - run: |',
    '          cargo build --quiet --locked -p gf-cli',
    '          GF_CLI="$PWD/target/debug/grand-finale" npm run test:e2e',
    '  verify:',
    '    steps:',
    '      - run: npm run test:e2e',
    '  half:',
    '    steps:',
    '      - run: GF_CLI=x npm run test:e2e',
    '  report:',
    '    steps:',
    '      - run: cargo xtask verify run --step rust,browser',
    '  whole:',
    '    steps:',
    '      - run: cargo xtask verify run',
    '  armed:',
    '    steps:',
    '      - run: |',
    '          cargo build --quiet --locked -p gf-cli',
    '          GF_CLI="$PWD/target/debug/grand-finale" cargo xtask verify run --step browser',
  ].join('\n');
  assert.deepEqual(unarmed(yaml), [
    'verify: runs the suite without GF_CLI',
    'half: names GF_CLI and builds no gf-cli',
    'report: runs the suite without GF_CLI',
    'whole: runs the suite without GF_CLI',
  ]);
});
