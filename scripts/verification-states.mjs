#!/usr/bin/env node
// The site in each state its verification pages can be in (ADR 0021), for
// tests/e2e/verification.spec.mjs. The build CI deploys shows one state; the others are built here
// from a copy of site/, so the browser sees every one:
//
//   measured   the fixture run of tests/e2e/verification/ (a test of every outcome) on the commit
//              it tested
//   mismatch   the same report beside another commit: named, never shown as that build's result
//   none       no report: "not measured", never 100 %
//
// Each state is site/ copied to target/verification-states/<state>/site (without the build and the
// social cards), its pages written by `cargo xtask verification site`, then built by Zola into
// target/verification-states/<state>/public under the same base URL as the real build, so a test
// serves it in place of site/public. Run after scripts/site-build.mjs, which writes the CSS.
//
//   node scripts/verification-states.mjs [--base-url <url>]
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const OUT = path.join(ROOT, 'target/verification-states');
export const FIXTURE = 'tests/e2e/verification';
/** The commit the fixture run tested, and another one. */
export const TESTED = '1cf574d5cd021935b8f967a43e032f89dad4b962';
export const OTHER = '0000000000000000000000000000000000000001';
export const STATES = { measured: TESTED, mismatch: OTHER, none: TESTED };
/** What a copy of the site leaves out: the build, the cards and the last run's pages. */
const SKIP = ['public', 'static/social', 'static/verification', 'content/overeni/beh', 'content/overeni/pokryti', 'content/verification/run', 'content/verification/coverage'];

/** The environment of a command: the process's, with `env` in place of every Actions variable. */
const environment = (env) => ({ ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(GITHUB|GF)_/.test(k))), ...env });

function run(cmd, argv, env = {}) {
  const r = spawnSync(cmd, argv, { cwd: ROOT, stdio: ['ignore', 'inherit', 'inherit'], env: environment(env) });
  if (r.status !== 0) throw new Error(`verification-states: ${cmd} ${argv.join(' ')} exited ${r.status}`);
}

/** The fixture run as a report, built by the same command CI runs. */
export function fixtureReport(out = path.join(OUT, 'report.json')) {
  fs.mkdirSync(path.dirname(out), { recursive: true });
  run('cargo', ['xtask', 'verification', 'build', '--sha', TESTED, '--out', out, '--doctests', 'success',
    '--junit', `${FIXTURE}/junit.xml`, '--test-list', `${FIXTURE}/test-list.json`, '--cobertura', `${FIXTURE}/cobertura.xml`], {
    GITHUB_RUN_ID: '7', GITHUB_WORKFLOW: 'ci', GITHUB_SERVER_URL: 'https://github.com', GITHUB_REPOSITORY: 'korczis/grand-finale',
    GF_TOOLCHAIN: 'rustc (fixture)',
  });
  return out;
}

export function build(baseUrl) {
  fs.rmSync(OUT, { recursive: true, force: true });
  const report = fixtureReport();
  for (const [state, commit] of Object.entries(STATES)) {
    const dir = path.join(OUT, state);
    const site = path.join(dir, 'site');
    fs.cpSync(path.join(ROOT, 'site'), site, {
      recursive: true,
      filter: (from) => !SKIP.some((s) => from === path.join(ROOT, 'site', s)),
    });
    run('cargo', ['xtask', 'verification', 'site', '--site', site, '--commit', commit, ...(state === 'none' ? [] : ['--report', report])]);
    run('zola', ['--root', site, 'build', '--force', '--output-dir', path.join(dir, 'public'), ...(baseUrl ? ['--base-url', baseUrl] : [])]);
  }
  return Object.keys(STATES).map((s) => path.join(OUT, s, 'public'));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const i = process.argv.indexOf('--base-url');
  for (const dir of build(i > 0 ? process.argv[i + 1] : undefined)) console.log(`verification-states: ${path.relative(ROOT, dir)}`);
}
