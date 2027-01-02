// Playwright for the built site. By default the tests open the production URLs (the Pages base,
// a subdirectory) and serve every request under it from site/public, the exact build CI deploys,
// so the absolute links, canonicals and the subdirectory are the real ones. GF_LIVE=1 drops the
// interception and runs the same tests against production itself.
import { defineConfig, devices } from '@playwright/test';

// Names the tests close to their own time limit once the suite is over; a warning, never a failure.
const NEAR_LIMIT = [new URL('../../scripts/near-limit.mjs', import.meta.url).pathname];

export default defineConfig({
  testDir: '.',
  outputDir: '../../test-results/e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  // Against production a passing outage of GitHub Pages is not the site's defect: the test is tried
  // again and listed as flaky. On the built site nothing is repeated.
  retries: process.env.GF_LIVE === '1' ? 2 : 0,
  workers: process.env.CI ? 4 : 6,
  // GF_REPORT_JSON names a file for the JSON reporter that `cargo xtask verify run --step browser`
  // reads into the verification report (crates/gf-verify/src/playwright.rs).
  reporter: process.env.GF_REPORT_JSON
    ? [['list'], NEAR_LIMIT, ['json', { outputFile: process.env.GF_REPORT_JSON }]]
    : [['list'], NEAR_LIMIT],
  globalSetup: './coverage-setup.mjs',
  globalTeardown: './coverage.mjs',
  use: { ...devices['Desktop Chrome'], trace: 'retain-on-failure' },
});
