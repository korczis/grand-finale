// The tests close to their own limit are named after the suite, and the run's verdict stays (I0538).
import assert from 'node:assert/strict';
import test from 'node:test';
import NearLimit, { near } from './near-limit.mjs';

const ran = (name, timeout, ...ms) => ({ timeout, results: ms.map((duration) => ({ duration })), titlePath: () => ['', 'a.spec.mjs', name] });
const said = (tests, ci) => {
  let text = '';
  const r = new NearLimit({ write: (t) => { text += t; }, ci });
  r.onBegin({}, { allTests: () => tests });
  assert.equal(r.onEnd(), undefined, 'it never changes the verdict');
  assert.equal(r.printsToStdio(), false);
  return text;
};

test('a test is judged by its own limit and its longest try', () => {
  const tests = [ran('exactly two thirds', 30_000, 20_000), ran('over', 30_000, 20_100), ran('long but allowed', 120_000, 60_000),
    ran('a slow first try', 30_000, 31_700, 9_000), ran('no limit', 0, 999_000), ran('never ran', 30_000)];
  assert.deepEqual(near(tests).map((t) => [t.name, t.seconds, t.limit]), [['a.spec.mjs › a slow first try', 31.7, 30], ['a.spec.mjs › over', 20.1, 30]]);
});

test('it warns once with the names, as an annotation on GitHub, and is silent when none is close', () => {
  const close = [ran('over', 30_000, 25_000), ran('fine', 30_000, 1_000)];
  assert.match(said(close, false), /^\nnear-limit: 1 test\(s\) .*\n {2}25\.0 s of 30 s: a\.spec\.mjs › over\n$/);
  assert.match(said(close, true), /^\n::warning title=Near the time limit::1 test\(s\) /);
  assert.equal(said([ran('fine', 30_000, 1_000)], true), '');
});

test('by default it writes to the log', (t) => {
  const write = t.mock.method(process.stdout, 'write', () => true);
  const r = new NearLimit();
  r.onBegin({}, { allTests: () => [ran('over', 30_000, 25_000)] });
  r.onEnd();
  const calls = write.mock.calls.map((c) => String(c.arguments[0]));
  write.mock.restore();
  assert.ok(calls.some((c) => c.includes('25.0 s of 30 s')));
});
