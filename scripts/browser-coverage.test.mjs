// Which of the site's scripts the browser coverage gate judges: every one git knows, so a new script
// cannot pass unseen, and an excuse goes when its script does.
import assert from 'node:assert/strict';
import test from 'node:test';
import { NOT_JUDGED, gated } from '../tests/e2e/coverage.mjs';

test('a script nobody listed is judged, and an excuse for one that is gone is refused', () => {
  const js = (f) => `site/static/js/${f}`;
  const files = ['README.md', 'site.js', 'gen/new.js', ...Object.keys(NOT_JUDGED)].map(js);
  assert.deepEqual(gated([...files, 'scripts/a.js', '']), ['gen/new.js', 'site.js']);
  assert.throws(() => gated([js('site.js')]), /is excused and is gone/);
});
