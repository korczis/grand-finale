#!/usr/bin/env node
// The one build of the site, run by CI (.github/workflows/pages.yml) and by hand alike, so the
// tested build is the deployed build:
//
//   1. the README signposts and the generated illustrations must be current (--check); the
//      README tree itself is not published here: the site explains the product, and the wiki
//      (generated from the same tree) and the architecture pages carry the technical detail;
//      the image manifest (registry/images/manifest.toml) must hold (scripts/images.mjs --check),
//      and its projection site/static/data/images.json, which gf/parts/photo.html reads, is written;
//   2. static/build.json records the commit the footer and revision.txt show;
//   3. Flowbite and Alpine are copied from node_modules (self-hosted, never a CDN);
//   4. Tailwind 4 compiles site/styles/app.css;
//   5. zola builds site/public (internal links checked as errors);
//   6. the vendored site-kit adds SEO, OG cards, sitemap, robots, llms.txt and 404, then gates links;
//      in between llms-full.mjs writes the text of every page into llms-full.txt,
//      scripts/relativize.mjs makes every link and asset relative, so the build works under any
//      host and path, and scripts/csp.mjs then gives every page its Content-Security-Policy,
//      derived from its own inline scripts as they are finally written, so no proxy in front of
//      the host can add a script or a request (I0495);
//   7. scripts/pictures.mjs refuses a JPEG, and scripts/link-graph.mjs a page too few pages reach or
//      that leads too few places;
//   8. scripts/page-inventory.mjs records every entity's pages and findings in target/page-inventory.json
//      and .md, and refuses a broken relation, an unreachable page or a journey that stops;
//   9. scripts/language-parity.mjs refuses a section, link, control, status, safety notice or
//      interface word that one language's page has and the other's lacks;
//  10. scripts/csp.mjs --check refuses a page whose policy is missing or no longer matches it.
//
//   node scripts/site-build.mjs [--base-url <url>] [--serve]

import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { read as readAddress } from './pages-address.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SITE = path.join(ROOT, 'site');
const OUT = path.join(SITE, 'public');
const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};
const serve = args.includes('--serve');

function run(cmd, argv, opts = {}) {
  console.log(`$ ${cmd} ${argv.join(' ')}`);
  const r = spawnSync(cmd, argv, { cwd: ROOT, stdio: 'inherit', ...opts });
  if (r.status !== 0) {
    console.error(`site-build: ${cmd} exited ${r.status}`);
    process.exit(r.status || 1);
  }
}

const pinned = fs.readFileSync(path.join(ROOT, '.zola-version'), 'utf8').trim();
const zolaVersion = execFileSync('zola', ['--version'], { encoding: 'utf8' }).trim().split(' ').pop();
if (zolaVersion !== pinned) {
  console.error(`site-build: zola ${zolaVersion} is not the pinned ${pinned} (.zola-version)`);
  process.exit(1);
}

run('cargo', ['xtask', 'gen', '--check']);
run('node', ['--test', 'scripts/front-matter.test.mjs']);
// The author's projects (I0472): only projects leave the CV, every line of the snapshot script tested.
run('node', ['--test', '--experimental-test-coverage', '--test-coverage-lines=100',
  '--test-coverage-include=scripts/author-projects.mjs', 'scripts/author-projects.test.mjs']);
// The site's one address (I0473), every line and branch of its check run by the test.
run('node', ['--test', '--experimental-test-coverage', '--test-coverage-include=scripts/pages-address.mjs',
  '--test-coverage-lines=100', '--test-coverage-branches=100', 'scripts/pages-address.test.mjs']);
run('node', ['scripts/front-matter.mjs']);
run('node', ['scripts/typography.mjs', '--check']);
run('node', ['scripts/containers.mjs']);
run('node', ['scripts/lists.mjs']);
run('node', ['scripts/composition.mjs']);
run('cargo', ['build', '--locked', '-p', 'gf-wasm', '--profile', 'wasm', '--target', 'wasm32-unknown-unknown']);
fs.mkdirSync(path.join(SITE, 'static/wasm'), { recursive: true });
fs.copyFileSync(path.join(process.env.CARGO_TARGET_DIR || path.join(ROOT, 'target'), 'wasm32-unknown-unknown/wasm/gf_wasm.wasm'), path.join(SITE, 'static/wasm/gf_wasm.wasm'));
// AlgoGlyph's server for the second opinion on the API page (I0501), from the pinned sources.
run('node', ['scripts/algoglyph-lab.mjs', path.join(SITE, 'static/wasm/algoglyph_lab.wasm')]);
fs.rmSync(path.join(SITE, 'static/social'), { recursive: true, force: true });
run('cargo', ['xtask', 'cards']);
run('node', ['--test', 'scripts/cards.test.mjs']);
run('node', ['scripts/cards.mjs', 'site/static']);
run('node', ['scripts/readme-index.mjs', '--check']);
run('node', ['scripts/tool-outputs.mjs', '--check']);
run('node', ['scripts/illustrations.mjs', '--check']);
run('node', ['scripts/images.mjs', '--check']);
run('node', ['scripts/images.mjs', '--project', 'site/static/data/images.json']);
const baseUrl = opt('--base-url');
run('cargo', ['xtask', 'api', ...(baseUrl ? [baseUrl] : [])]);
const head = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: ROOT, encoding: 'utf8' });
const commit = process.env.GITHUB_SHA || (head.status === 0 ? head.stdout.trim() : '0000000000000000000000000000000000000000');
const build = {
  commit,
  built_at: new Date().toISOString().replace(/\.\d+Z$/, 'Z'),
};
fs.writeFileSync(path.join(SITE, 'static/build.json'), `${JSON.stringify(build, null, 2)}\n`);

const vendor = path.join(SITE, 'static/vendor');
fs.mkdirSync(vendor, { recursive: true });
for (const [from, to] of [
  ['flowbite/dist/flowbite.min.js', 'flowbite.min.js'],
  ['alpinejs/dist/cdn.min.js', 'alpine.min.js'],
  ['cytoscape/dist/cytoscape.min.js', 'cytoscape.min.js'],
  ['elkjs/lib/elk-api.js', 'elk-api.js'],
  ['elkjs/lib/elk-worker.min.js', 'elk-worker.min.js'],
  ['echarts/dist/echarts.common.min.js', 'echarts.min.js'],
  // Apache-2.0: its licence and notice are served beside it.
  ['swagger-ui-dist/swagger-ui-bundle.js', 'swagger-ui-bundle.js'],
  ['swagger-ui-dist/LICENSE', 'swagger-ui.LICENSE.txt'],
  ['swagger-ui-dist/NOTICE', 'swagger-ui.NOTICE.txt'],
]) {
  fs.copyFileSync(path.join(ROOT, 'node_modules', from), path.join(vendor, to));
}

run(path.join(ROOT, 'node_modules/.bin/tailwindcss'), ['-i', 'site/styles/app.css', '-o', 'site/static/css/app.css', '--minify']);
// Swagger UI's own styles, then the site's over them: one file, fetched with the explorer. Its
// `debug-grid` classes draw a designer's grid from a JPEG and nothing uses them, so they stay out.
const styles = ['node_modules/swagger-ui-dist/swagger-ui.css', 'site/styles/explorer.css'].map((f) => fs.readFileSync(path.join(ROOT, f), 'utf8'));
fs.writeFileSync(path.join(SITE, 'static/css/explorer.css'), styles.join('\n').replace(/\/\*# sourceMappingURL=.*?\*\//g, '').replace(/\.swagger-ui \.debug-grid[^{}]*\{[^{}]*\}/g, ''));

if (serve) {
  run('zola', ['--root', 'site', 'serve']);
  process.exit(0);
}
run('zola', ['--root', 'site', 'build', '--force', '--output-dir', OUT, ...(baseUrl ? ['--base-url', baseUrl] : [])]);
fs.writeFileSync(path.join(OUT, 'revision.txt'), `${commit}\n`);
fs.writeFileSync(path.join(OUT, 'build.json'), `${JSON.stringify(build, null, 2)}\n`);
// The data behind the verification page: open until `cargo xtask verify publish` fills both (ADR 0023).
fs.mkdirSync(path.join(OUT, 'verification'), { recursive: true });
fs.writeFileSync(path.join(OUT, 'verification/report.json'), `${JSON.stringify({ schema: 'grand-finale.verification-summary/v1', state: 'not_collected', commit, producers: [], checks: [] }, null, 2)}\n`);
// Its links show the code that was checked, not what main holds when they are followed.
for (const f of ['overeni/index.html', 'en/verification/index.html'].map((p) => path.join(OUT, p))) {
  fs.writeFileSync(f, fs.readFileSync(f, 'utf8').replaceAll('/blob/main/', `/blob/${commit}/`));
}

const kit = ['--config', 'site/site-kit.json', ...(baseUrl ? ['--site', `${baseUrl.replace(/\/$/, '')}/`] : []), '--commit', commit];
run('node', ['scripts/vendor/site-kit/seo.mjs', OUT, ...kit]);
const site = baseUrl ? `${baseUrl.replace(/\/$/, '')}/` : JSON.parse(fs.readFileSync(path.join(SITE, 'site-kit.json'), 'utf8')).site;
run('node', ['scripts/llms-full.mjs', OUT, '--site', site]);
// Content links are written from the declared address's root (registry/site.toml, I0473).
const authored = new URL(readAddress(ROOT).declared).pathname;
run('node', ['scripts/relativize.mjs', OUT, '--site', site, '--authored', authored]);
// After relativize: the policy hashes each inline script as the page finally carries it.
run('node', ['scripts/csp.mjs', OUT]);
run('node', ['scripts/vendor/site-kit/links.mjs', OUT, ...kit]);
run('node', ['--test', 'scripts/pictures.test.mjs']);
run('node', ['scripts/pictures.mjs', OUT]);
run('node', ['scripts/link-graph.mjs', OUT, '--site', site, '--policy', 'site/link-graph.json']);
fs.mkdirSync(path.join(ROOT, 'target'), { recursive: true });
run('node', ['scripts/page-inventory.mjs', OUT, '--site', site, '--bar', 'site/page-bar.json', '--json', 'target/page-inventory.json', '--md', 'target/page-inventory.md']);
run('node', ['scripts/api-gate.mjs', OUT, '--site', site]);
run('node', ['--test', '--test-reporter=dot', 'scripts/tools.test.mjs', 'scripts/parity.test.mjs', 'scripts/mcp-server.test.mjs', 'scripts/algoglyph-lab.test.mjs', 'scripts/gf-lesson.test.mjs']);
run('node', ['scripts/language-parity.mjs', OUT, '--site', site, '--policy', 'site/language-parity.json']);
run('node', ['scripts/csp.mjs', OUT, '--check']);
console.log(`site-build: ${OUT} ready (commit ${commit.slice(0, 7)})`);
