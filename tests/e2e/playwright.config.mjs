// Playwright for the built site. By default the tests open the production URLs (the Pages base,
// a subdirectory) and serve every request under it from site/public, the exact build CI deploys,
// so the absolute links, canonicals and the subdirectory are the real ones. GF_LIVE=1 drops the
// interception and runs the same tests against production itself.
import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: '.',
  outputDir: '../../test-results/e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: 0,
  workers: process.env.CI ? 4 : 6,
  reporter: [['list']],
  globalSetup: './coverage-setup.mjs',
  globalTeardown: './coverage.mjs',
  use: { ...devices['Desktop Chrome'], trace: 'retain-on-failure' },
});
