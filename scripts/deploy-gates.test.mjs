// Production gets nothing a gate refused (I0059): the deploy of pages.yml needs the job that built
// the site and every other workflow, each called from pages.yml, so it also runs once on main.
// Before, a deploy waited for the site alone, and a commit whose Rust tests or proofs failed could
// still be served. The workflows are held to one plain form, so a way around it has to change a
// line this test reads. What it cannot see: a re-run of an old run uses that commit's workflows, and
// a gate whose own step cannot fail, such as `true || cargo test`.
// A reporter judges nothing: it starts only when another run has finished (workflow_run), may
// write no contents and no Pages, and deploys nothing, so deploy does not wait for it
// (verification-publish.yml, ADR 0021). Anything more makes it a workflow like any other.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const DIR = new URL('../.github/workflows/', import.meta.url);
const DEPLOY = 'pages.yml';
const ON_MAIN = "github.ref == 'refs/heads/main' && github.event_name != 'pull_request'";
const CALL = /^ {4}uses: \.\/\.github\/workflows\/([\w.-]+)$/m;

/** A workflow without its comments, so nothing counts because a comment says so. */
const plain = (yaml) => yaml.replace(/(^|\s)#.*$/gm, '$1').replace(/[ \t]+$/gm, '');

/** The jobs of a workflow, each as its text, keyed by job id. */
function jobs(yaml) {
  const out = {};
  for (const part of (yaml.split(/^jobs:\s*$/m)[1] ?? '').split(/^ {2}(?=[A-Za-z0-9_-]+:\s*$)/m)) {
    const id = part.match(/^([A-Za-z0-9_-]+):\s*$/m);
    if (id) out[id[1]] = part;
  }
  return out;
}

/** Whether a workflow only reports on finished runs: see the header. */
export function reporter(text) {
  // The block under a bare `on:`, up to the next key of the top level.
  const on = text.match(/^on:[ \t]*\n((?:[ \t].*\n|[ \t]*\n)*)/m)?.[1] ?? '';
  const triggers = [...on.matchAll(/^ {2}([a-z_]+):/gm)].map((m) => m[1]);
  return triggers.length === 1 && triggers[0] === 'workflow_run'
    && !/\b(contents|pages|id-token|deployments|actions): *write\b|write-all/.test(text)
    && !/actions\/deploy-pages|github-pages/.test(text);
}

const needs = (job) => (job.match(/^ {4}needs: *\[?([^\]\n]*)/m)?.[1] ?? '').split(',').map((x) => x.trim()).filter(Boolean);
const when = (job) => job.match(/^ {4}if:(.*)$/m)?.[1].trim();

/** What lets a refused commit reach production, or runs a gate twice. `files` maps name to text. */
export function holes(files) {
  const out = [];
  const texts = Object.fromEntries(Object.entries(files).map(([f, t]) => [f, plain(t)]));
  const pages = jobs(texts[DEPLOY]);
  const waits = needs(pages.deploy ?? '');
  if (when(pages.deploy ?? '') !== ON_MAIN) out.push('deploy runs on another condition');
  for (const [id, text] of Object.entries(pages)) {
    const call = text.match(CALL);
    if (call && when(text) !== ON_MAIN) out.push(`${id} calls ${call[1]} on another condition than deploy`);
    // Only what checks production may come after the deploy; a gate never does.
    const after = needs(text).includes('deploy') && !call;
    if (id !== 'deploy' && !after && !waits.includes(id)) out.push(`deploy does not wait for ${id}`);
  }
  for (const [file, text] of Object.entries(texts)) {
    if (/continue-on-error/.test(text)) out.push(`${file} lets a failure pass`);
    for (const [id, job] of Object.entries(jobs(text))) {
      const deploys = /actions\/deploy-pages|github-pages/.test(job);
      if (deploys && !(file === DEPLOY && id === 'deploy')) out.push(`${file} deploys from ${id} too`);
      if (file !== DEPLOY && when(job) !== undefined) out.push(`${file} can skip ${id}`);
    }
    if (file === DEPLOY || reporter(text)) continue;
    if (!Object.values(pages).some((t) => t.match(CALL)?.[1] === file)) out.push(`${DEPLOY} does not call ${file}`);
    if (!/^ {2}workflow_call:$/m.test(text)) out.push(`${file} cannot be called`);
    if (/\b(push|workflow_run)\b/.test(text.split(/^jobs:/m)[0])) out.push(`${file} runs by itself on main`);
  }
  return out;
}

const read = () => Object.fromEntries(readdirSync(DIR).filter((f) => /\.ya?ml$/.test(f)).map((f) => [f, readFileSync(new URL(f, DIR), 'utf8')]));

test('a deploy waits for the site and for every workflow that judges a change', () => {
  const files = read();
  assert.ok(Object.keys(files).length >= 3);
  assert.deepEqual(holes(files), []);
});

// Most of these were found by a reviewer who tried to get a red gate past the first version.
test('each way around a gate is named', () => {
  const files = read();
  const NEEDS = 'needs: [site, engine, proofs]';
  const ship = (on) => `name: fast\n${on}jobs:\n  ship:\n    steps:\n      - uses: actions/deploy-pages@v4\n`;
  const change = (file, ...swaps) => holes({ ...files, [file]: swaps.reduce((text, [from, to]) => {
    assert.ok(text.includes(from), `${file} holds ${from}`);
    return text.replace(from, to);
  }, files[file]) });
  const added = (name, text) => holes({ ...files, [name]: text });
  const names = (found, ...want) => assert.deepEqual(found, want);

  names(change(DEPLOY, [NEEDS, 'needs: site']), 'deploy does not wait for engine', 'deploy does not wait for proofs');
  names(change(DEPLOY, [NEEDS, 'needs: [site, proofs]'], ['  engine:\n', '  engine:\n    needs: deploy\n']), 'deploy does not wait for engine');
  for (const other of ['always() && ', 'success() || ', '>-\n      always() && ']) {
    names(change(DEPLOY, [`${NEEDS}\n    if: `, `${NEEDS}\n    if: ${other}`]), 'deploy runs on another condition');
  }
  names(change(DEPLOY, ['  engine:\n    if: github.ref', '  engine:\n    if: false && github.ref']), 'engine calls ci.yml on another condition than deploy');
  names(change(DEPLOY, ['    uses: ./.github/workflows/ci.yml', '    # uses: ./.github/workflows/ci.yml\n    uses: ./.github/workflows/lean.yml']), 'pages.yml does not call ci.yml');
  names(change('ci.yml', ['  rust:\n', '  rust:\n    continue-on-error: true\n']), 'ci.yml lets a failure pass');
  names(change('ci.yml', ['      - name: clippy\n', '      - name: clippy\n        continue-on-error: true\n']), 'ci.yml lets a failure pass');
  names(change('ci.yml', ['  rust:\n', "  rust:\n    if: github.event_name == 'pull_request'\n"]), 'ci.yml can skip rust');
  names(change('ci.yml', ['  workflow_call:\n', '  push:\n    branches: [main]\n']), 'ci.yml cannot be called', 'ci.yml runs by itself on main');
  for (const on of ['on:\n  push:\n    branches: [main]\n', 'on:\n  workflow_run:\n    workflows: [pages]\n']) {
    names(added('fast.yml', ship(on)), 'fast.yml deploys from ship too', 'pages.yml does not call fast.yml', 'fast.yml cannot be called', 'fast.yml runs by itself on main');
  }
  for (const on of ['on: [pull_request]\n', '"on":\n  pull_request:\n']) {
    names(added('new.yaml', `name: new\n${on}jobs:\n  a:\n    runs-on: x\n`), 'pages.yml does not call new.yaml', 'new.yaml cannot be called');
  }
});

test('a reporter judges nothing, and one that could is a workflow like any other', () => {
  const files = read();
  const publish = files['verification-publish.yml'];
  assert.ok(reporter(publish));
  const report = (on, rest = '') => `name: r\non:\n${on}permissions:\n  checks: write\n${rest}jobs:\n  a:\n    runs-on: x\n`;
  const RUN = '  workflow_run:\n    workflows: [ci]\n    types: [completed]\n';
  assert.deepEqual(holes({ ...files, 'r.yml': report(RUN) }), []);
  const refused = ['pages.yml does not call r.yml', 'r.yml cannot be called', 'r.yml runs by itself on main'];
  // Another trigger beside it, a write it could change the site or the repository with, or a
  // deploy: each makes it a gate deploy has to wait for.
  assert.deepEqual(holes({ ...files, 'r.yml': report(`${RUN}  push:\n    branches: [main]\n`) }), refused);
  for (const write of ['contents: write', 'pages: write', 'id-token: write', 'actions: write']) {
    assert.deepEqual(holes({ ...files, 'r.yml': report(RUN).replace('checks: write', `checks: write\n  ${write}`) }), refused);
  }
  assert.deepEqual(holes({ ...files, 'r.yml': report('  workflow_dispatch:\n') }), refused.slice(0, 2));
  // A reporter still never lets a failure pass, nor skips a job.
  assert.deepEqual(holes({ ...files, 'r.yml': `${report(RUN)}    continue-on-error: true\n` }), ['r.yml lets a failure pass']);
});
