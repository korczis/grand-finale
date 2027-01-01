// node --test scripts/production-current.test.mjs: a production that fell behind the trunk is named.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { behind, history, main, GRACE_HOURS } from './production-current.mjs';

const ROOT = path.resolve(import.meta.dirname, '..');
const HOUR = 3_600_000;
const now = Date.parse('2027-01-02T12:00:00Z');
const ago = (hours) => new Date(now - hours * HOUR).toISOString();

test('the newest commit is current, however old it is', () => {
  assert.equal(behind('a', [{ sha: 'a', at: ago(900) }], now), '');
});

test('a commit may wait for its deploy, but not past the grace', () => {
  const trunk = (hours) => [{ sha: 'b', at: ago(hours) }, { sha: 'a', at: ago(900) }];
  assert.equal(behind('a', trunk(GRACE_HOURS - 1), now), '');
  assert.match(behind('a', trunk(GRACE_HOURS), now), /lacks 1 commit\(s\).*b has waited 24 h/);
});

test('a fresh merge does not hide one that has waited for days', () => {
  const trunk = [{ sha: 'c', at: ago(0) }, { sha: 'b', at: ago(50) }, { sha: 'a', at: ago(90) }];
  assert.match(behind('a', trunk, now), /lacks 2 commit\(s\).*b has waited 50 h/);
});

test('a page that is no commit, or one of another history, is refused', () => {
  assert.match(behind('<html>', [{ sha: 'a', at: ago(0) }], now), /no commit of the trunk/);
});

test('the history is read from the checkout, and the answer from production', async () => {
  const [newest] = history(ROOT);
  assert.match(newest.sha, /^[0-9a-f]{40}$/);
  assert.ok(Date.parse(newest.at) > 0);
  const asked = [];
  const serves = (body, status = 200) => async (url) => {
    asked.push(url);
    return new Response(body, { status });
  };
  assert.equal((await main(ROOT, serves(`${newest.sha}\n`))).code, 0);
  assert.match(asked[0], /^https:\/\/.+\/revision\.txt\?nocache=\d+$/);
  assert.equal((await main(ROOT, serves('0'.repeat(40)))).code, 1);
  const down = await main(ROOT, serves('', 503));
  assert.deepEqual([down.code, /answers 503$/.test(down.line)], [1, true]);
});
