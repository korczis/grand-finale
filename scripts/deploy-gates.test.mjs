// Production gets nothing a gate refused (I0059): the deploy of pages.yml needs the job that built
// the site and every other workflow that judges a change, each called from pages.yml, so it also
// runs once on main. Before, a deploy waited for the site alone, and a commit whose Rust tests or
// proofs failed could still be served.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const DIR = new URL('../.github/workflows/', import.meta.url);
const DEPLOY = 'pages.yml';

/** The jobs of a workflow, each as its text, keyed by job id. */
function jobs(yaml) {
  const out = {};
  for (const part of (yaml.split(/^jobs:\s*$/m)[1] ?? '').split(/^ {2}(?=[A-Za-z0-9_-]+:\s*$)/m)) {
    const id = part.match(/^([A-Za-z0-9_-]+):\s*$/m);
    if (id) out[id[1]] = part;
  }
  return out;
}

const triggers = (yaml) => yaml.match(/^on:\s*\n((?: .*\n|\n)*)/m)?.[1] ?? '';
const needs = (job) => (job.match(/^ {4}needs: *\[?([^\]\n]*)/m)?.[1] ?? '').split(',').map((x) => x.trim()).filter(Boolean);

/** What lets a refused commit reach production, or runs a gate twice. `files` maps name to text. */
export function holes(files) {
  const out = [];
  const pages = jobs(files[DEPLOY]);
  const waits = needs(pages.deploy ?? '');
  for (const [id, text] of Object.entries(pages)) {
    if (needs(text).includes('deploy') || id === 'deploy') continue;
    if (!waits.includes(id)) out.push(`deploy does not wait for ${id}`);
  }
  // A skipped job lets `always()` or `!cancelled()` deploy anyway.
  if (/^ {4}if:.*(always|cancelled|failure)\(\)/m.test(pages.deploy ?? '')) out.push('deploy runs after a refusal');
  for (const [file, yaml] of Object.entries(files)) {
    if (file === DEPLOY || !/^ {2}pull_request:/m.test(triggers(yaml))) continue;
    if (!Object.values(pages).some((t) => t.includes(`uses: ./.github/workflows/${file}`))) out.push(`${DEPLOY} does not call ${file}`);
    if (!/^ {2}workflow_call:/m.test(triggers(yaml))) out.push(`${file} cannot be called`);
    if (/^ {2}push:/m.test(triggers(yaml))) out.push(`${file} runs a second time on a push`);
  }
  return out;
}

const read = () => Object.fromEntries(readdirSync(DIR).filter((f) => f.endsWith('.yml')).map((f) => [f, readFileSync(new URL(f, DIR), 'utf8')]));

test('a deploy waits for the site and for every workflow that judges a change', () => {
  const files = read();
  assert.ok(Object.keys(files).length >= 3);
  assert.deepEqual(holes(files), []);
});

test('each way around a gate is named', () => {
  const files = read();
  const change = (file, from, to) => {
    assert.ok(files[file].includes(from), `${file} holds ${from}`);
    return holes({ ...files, [file]: files[file].replace(from, to) });
  };
  assert.deepEqual(change(DEPLOY, 'needs: [site, engine, proofs]', 'needs: site'), [
    'deploy does not wait for engine', 'deploy does not wait for proofs']);
  assert.deepEqual(change(DEPLOY, 'uses: ./.github/workflows/ci.yml', 'uses: ./.github/workflows/lean.yml'), [
    'pages.yml does not call ci.yml']);
  assert.deepEqual(change(DEPLOY, "needs: [site, engine, proofs]\n    if: ", "needs: [site, engine, proofs]\n    if: always() && "), [
    'deploy runs after a refusal']);
  assert.deepEqual(change('ci.yml', '  workflow_call:\n', '  push:\n    branches: [main]\n'), [
    'ci.yml cannot be called', 'ci.yml runs a second time on a push']);
  assert.deepEqual(holes({ ...files, 'new.yml': 'on:\n  workflow_call:\n  pull_request:\njobs:\n' }), [
    'pages.yml does not call new.yml']);
});
