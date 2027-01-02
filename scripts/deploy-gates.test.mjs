// Production gets nothing a gate refused (I0059): the deploy of pages.yml needs the job that built
// the site and every other workflow, each called from pages.yml, so it also runs once on main.
// Before, a deploy waited for the site alone, and a commit whose Rust tests or proofs failed could
// still be served. The workflows are held to one plain form, so a way around it has to change a
// line this test reads. What it cannot see: a re-run of an old run uses that commit's workflows, and
// a gate whose own step cannot fail, such as `true || cargo test`.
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

/** A workflow that only watches: the clock or a person starts it, so it judges no change. */
const watches = (text) => {
  const on = text.split(/^on:\s*$/m)[1]?.split(/^(?=\S)/m)[0] ?? '';
  const starts = [...on.matchAll(/^ {2}(\w+):/gm)].map((m) => m[1]);
  return starts.includes('schedule') && starts.every((s) => ['schedule', 'workflow_dispatch'].includes(s));
};

/** The actions of a workflow that a tag names. Whoever holds the action can move its tag to other
 *  code; a commit stays what was reviewed, and the version beside it says which one it is. */
const unpinned = (yaml) => [...yaml.matchAll(/^\s*(?:- )?uses: *(?! |\.\/)(.*)$/gm)].map((m) => m[1].trim())
  .filter((u) => !/^[\w./-]+@[0-9a-f]{40} # v\d+\.\d+\.\d+$/.test(u));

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
  for (const [file, yaml] of Object.entries(files)) out.push(...unpinned(yaml).map((u) => `${file} uses ${u}, not a commit with its version`));
  for (const [file, text] of Object.entries(texts)) {
    if (/continue-on-error/.test(text)) out.push(`${file} lets a failure pass`);
    for (const [id, job] of Object.entries(jobs(text))) {
      const deploys = /actions\/deploy-pages|github-pages/.test(job);
      if (deploys && !(file === DEPLOY && id === 'deploy')) out.push(`${file} deploys from ${id} too`);
      if (file !== DEPLOY && !watches(text) && when(job) !== undefined) out.push(`${file} can skip ${id}`);
    }
    if (file === DEPLOY || watches(text)) continue;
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

// Running the deploy job of the last good run again is the way back, and it needs that run's site.
test('the site of a run is kept long enough to go back to it', () => {
  const upload = plain(read()[DEPLOY]).split('actions/upload-pages-artifact')[1] ?? '';
  const days = Number(upload.split(/^ {6}- /m)[0].match(/^ {10}retention-days: (\d+)$/m)?.[1]);
  assert.ok(days >= 14, `kept ${days} days`);
});

// What is served is the tested site with its results, so the one tree `deploy` can take is the one
// `report` uploads after a pass, by a name that says which attempt made it (ADR 0023).
test('the deploy takes the tree the report published, and no other job uploads one', () => {
  const pages = jobs(plain(read()[DEPLOY]));
  const uploads = Object.entries(pages).filter(([, job]) => job.includes('actions/upload-pages-artifact')).map(([id]) => id);
  assert.deepEqual(uploads, ['report']);
  assert.match(pages.deploy, /^ {10}artifact_name: \$\{\{ needs\.report\.outputs\.published \}\}$/m);
  const named = 'site-published-${{ github.run_attempt }}';
  assert.ok(pages.report.includes(`      published: ${named}\n`) && pages.report.includes(`          name: ${named}\n`));
  // No step that checks or fills may be skipped: only what is kept after a failure has a condition.
  const conditions = [...pages.report.matchAll(/^ {6}(?:- | {2}) *["']?if["']? *: *(.*)$/gm)].map((m) => m[1]);
  assert.deepEqual(conditions, ['${{ !cancelled() }}', '${{ !cancelled() }}']);
  assert.match(pages.report, /^ {10}GF_FILLED: '1'$/m);
  const at = (step) => { const i = pages.report.indexOf(step); assert.ok(i > 0, step); return i; };
  const order = ['xtask verify collect', 'xtask verify publish', 'verification.spec.mjs', 'upload-pages-artifact'].map(at);
  assert.deepEqual(order, [...order].sort((a, b) => a - b));
});

// Most of these were found by a reviewer who tried to get a red gate past the first version.
test('each way around a gate is named', () => {
  const files = read();
  const NEEDS = 'needs: [site, engine, proofs, report]';
  const ship = (on) => `name: fast\n${on}jobs:\n  ship:\n    steps:\n      - uses: actions/deploy-pages@${'0'.repeat(40)} # v4.0.0\n`;
  const change = (file, ...swaps) => holes({ ...files, [file]: swaps.reduce((text, [from, to]) => {
    assert.ok(text.includes(from), `${file} holds ${from}`);
    return text.replace(from, to);
  }, files[file]) });
  const added = (name, text) => holes({ ...files, [name]: text });
  const names = (found, ...want) => assert.deepEqual(found, want);

  names(change(DEPLOY, [NEEDS, 'needs: site']), 'deploy does not wait for engine', 'deploy does not wait for proofs', 'deploy does not wait for report');
  names(change(DEPLOY, [NEEDS, 'needs: [site, proofs, report]'], ['  engine:\n', '  engine:\n    needs: deploy\n']), 'deploy does not wait for engine');
  for (const other of ['always() && ', 'success() || ', '>-\n      always() && ']) {
    names(change(DEPLOY, [`${NEEDS}\n    if: `, `${NEEDS}\n    if: ${other}`]), 'deploy runs on another condition');
  }
  names(change(DEPLOY, ['  engine:\n    if: github.ref', '  engine:\n    if: false && github.ref']), 'engine calls ci.yml on another condition than deploy');
  names(change(DEPLOY, ['    uses: ./.github/workflows/ci.yml', '    # uses: ./.github/workflows/ci.yml\n    uses: ./.github/workflows/lean.yml']), 'pages.yml does not call ci.yml');
  names(change('ci.yml', ['  rust:\n', '  rust:\n    continue-on-error: true\n']), 'ci.yml lets a failure pass');
  names(change('ci.yml', ['      - name: test\n', '      - name: test\n        continue-on-error: true\n']), 'ci.yml lets a failure pass');
  names(change('ci.yml', ['  rust:\n', "  rust:\n    if: github.event_name == 'pull_request'\n"]), 'ci.yml can skip rust');
  // A watcher is free of the chain only while nothing but the clock or a person starts it.
  names(change('daily.yml', ['  workflow_dispatch:\n', '  workflow_dispatch:\n  pull_request:\n']), 'daily.yml can skip tell', 'pages.yml does not call daily.yml', 'daily.yml cannot be called');
  names(change('daily.yml', ['  advisories:\n', '  advisories:\n    continue-on-error: true\n']), 'daily.yml lets a failure pass');
  names(added('night.yml', ship('on:\n  schedule:\n    - cron: x\n')), 'night.yml deploys from ship too');
  for (const [uses, said] of [['actions/a@v4', 'actions/a@v4'], [`actions/a@${'0'.repeat(40)}`, `actions/a@${'0'.repeat(40)}`], ['docker://alpine', 'docker://alpine']]) {
    names(change('ci.yml', ['    steps:\n', `    steps:\n      - uses: ${uses}\n`]), `ci.yml uses ${said}, not a commit with its version`);
  }
  names(change('ci.yml', ['  workflow_call:\n', '  push:\n    branches: [main]\n']), 'ci.yml cannot be called', 'ci.yml runs by itself on main');
  for (const on of ['on:\n  push:\n    branches: [main]\n', 'on:\n  workflow_run:\n    workflows: [pages]\n']) {
    names(added('fast.yml', ship(on)), 'fast.yml deploys from ship too', 'pages.yml does not call fast.yml', 'fast.yml cannot be called', 'fast.yml runs by itself on main');
  }
  for (const on of ['on: [pull_request]\n', '"on":\n  pull_request:\n']) {
    names(added('new.yaml', `name: new\n${on}jobs:\n  a:\n    runs-on: x\n`), 'pages.yml does not call new.yaml', 'new.yaml cannot be called');
  }
});
