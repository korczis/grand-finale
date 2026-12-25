// "Run it here" (I0510): the module the site ships answers every algorithm's reference case with the
// answer its package states, and a different answer is never called the same. scripts/site-build.mjs
// runs this after the build.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { matches, tried } from '../site/static/js/gf-lesson.js';
import { serverFrom } from '../site/static/js/gf-second-opinion.js';

const SITE = path.join(path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'), 'site/public');
const { algorithms } = JSON.parse(fs.readFileSync(path.join(SITE, 'algorithms.json'), 'utf8'));
const ask = await serverFrom(fs.readFileSync(path.join(SITE, 'wasm/algoglyph_lab.wasm')));

test('every algorithm answers its reference case as its package states', () => {
  assert.ok(algorithms.length > 2);
  for (const a of algorithms) {
    const { same, answer, ms, runs } = tried(a, ask);
    assert.ok(same, `${a.id}: ${JSON.stringify(answer)}`);
    assert.ok(ms > 0 && runs >= 5, a.id);
    const [key] = Object.keys(a.example.expect);
    const other = { ...a, example: { ...a.example, expect: { ...a.example.expect, [key]: 'something else' } } };
    assert.equal(tried(other, ask, clock(100)).same, false, a.id);
  }
});

/** A clock that moves by `step` at each look. */
function clock(step) {
  let t = 0;
  return () => (t += step);
}

test('it runs at least five times, then until its time is up, and gives the median', () => {
  const a = { tool: 't', example: { input: 1, expect: { y: 1 }, within: 0 } };
  let calls = 0;
  const fake = () => { calls += 1; return { y: 1, more: 2 }; };
  assert.deepEqual(tried(a, fake, clock(100)), { answer: { y: 1 }, same: true, ms: 100, runs: 5 });
  assert.equal(calls, 5);
  assert.ok(tried(a, fake, clock(1)).runs > 50);
});

test('numbers may differ by the stated tolerance only, everything else not at all', () => {
  assert.ok(matches([1, { x: 2.4, more: 1 }, 'a', null, true], [1.4, { x: 2 }, 'a', null, true], 0.4 + 1e-12));
  for (const [got, stated] of [[1.1, 1], ['1', 1], [undefined, 1], [[1], [1, 2]], [[1, 2], [1]], [{}, [1]], [null, { x: 1 }], [{ x: 2 }, { x: 1 }], [false, true], ['a', 'b'], [NaN, 1]]) {
    assert.equal(matches(got, stated), false, JSON.stringify([got, stated]));
  }
});
