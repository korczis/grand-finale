// One test of each outcome Playwright reports: passed, failed with markup, flaky, skipped.
import { existsSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { test, expect } from '@playwright/test';

const marker = fileURLToPath(new URL('../target/flaky-marker-e2e', import.meta.url));

test.describe('probe', () => {
  test('passes', () => {
    expect(1 + 1).toBe(2);
  });

  test('fails with markup', () => {
    expect('<script>alert(1)</script> & "x"').toBe('safe');
  });

  test('passes on the second attempt', () => {
    if (existsSync(marker)) {
      rmSync(marker);
      return;
    }
    writeFileSync(marker, '1');
    throw new Error('first attempt fails');
  });

  test('is skipped on purpose', () => {
    test.skip(true, 'the probe skips it on purpose');
  });
});
