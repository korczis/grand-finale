// Clears the previous run's coverage, so the gate judges this run only, and its copy of the live
// site. In the live check it then reads every page once, for all the tests that walk the site.
// On the build it builds the site in every verification state (scripts/verification-states.mjs) for
// verification.spec.mjs: the build CI deploys shows only one.
import fs from 'node:fs';
import { build } from '../../scripts/verification-states.mjs';
import { BASE, COVERAGE_DIR, LIVE, LIVE_DIR, readAhead, sitemapUrls } from './fixtures.mjs';

export default async function setup() {
  for (const dir of [COVERAGE_DIR, LIVE_DIR]) fs.rmSync(dir, { recursive: true, force: true });
  if (LIVE) await readAhead(sitemapUrls().map((url) => `${url.slice(BASE.length)}index.html`));
  else build(BASE.replace(/\/$/, ''));
}
