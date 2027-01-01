// The probe's Playwright run: one retry, the JSON reporter the verification contract reads.
// No browser is launched; the tests exercise the reporter, not a page.
import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: '.',
  retries: 1,
  workers: 1,
  outputDir: '../target/playwright',
  reporter: [['json', { outputFile: '../target/playwright.json' }]],
});
