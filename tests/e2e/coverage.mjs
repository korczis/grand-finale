// The coverage gate for the site's own scripts. Each test writes the V8 coverage of every load of a
// script under site/static/js; a byte counts as run when any load ran it (union across loads and
// tests). A line is run when its first non-blank byte ran. Every script git tracks there, or is
// about to, must have every executable line run; one that is not judged is listed with its reason.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { COVERAGE_DIR, LIVE, ROOT } from './fixtures.mjs';

const JS = 'site/static/js/';
// Scripts not judged in a browser, each with its reason, said on every run.
export const NOT_JUDGED = {
  'gen/tool-outputs.js': 'Ajv compiles it from the output schemas; scripts/tool-outputs.test.mjs runs the compiler and what it writes',
};

/** The scripts to judge, by their path under site/static/js: found by git, never listed by hand. */
export function gated(files, notJudged = NOT_JUDGED) {
  const scripts = files.filter((f) => f.startsWith(JS) && f.endsWith('.js')).map((f) => f.slice(JS.length));
  const gone = Object.keys(notJudged).filter((f) => !scripts.includes(f));
  if (gone.length) throw new Error(`coverage gate: ${gone.join(', ')} is excused and is gone`);
  return scripts.filter((f) => !(f in notJudged)).sort();
}

const tracked = () => execFileSync('git', ['ls-files', '-co', '--exclude-standard', JS], { cwd: ROOT, encoding: 'utf8' }).split('\n');

function covered(source, entries) {
  const run = new Uint8Array(source.length);
  for (const e of entries) {
    const count = new Int32Array(source.length).fill(-1);
    for (const fn of e.functions) {
      for (const r of fn.ranges) count.fill(r.count, r.startOffset, Math.min(r.endOffset, source.length));
    }
    for (let i = 0; i < source.length; i++) if (count[i] > 0) run[i] = 1;
  }
  return run;
}

function uncoveredLines(source, run) {
  const out = [];
  let offset = 0;
  source.split('\n').forEach((line, i) => {
    const t = line.trim();
    const first = offset + line.search(/\S/);
    const executable = t && !t.startsWith('//') && !/^[\]})]+[,;)]*$/.test(t);
    if (executable && !run[first]) out.push(i + 1);
    offset += line.length + 1;
  });
  return out;
}

export default function gate() {
  if (LIVE || process.env.GF_COVERAGE_GATE === '0' || !fs.existsSync(COVERAGE_DIR)) return;
  const byFile = {};
  for (const f of fs.readdirSync(COVERAGE_DIR)) {
    for (const e of JSON.parse(fs.readFileSync(path.join(COVERAGE_DIR, f), 'utf8'))) {
      const name = new URL(e.url).pathname.split('/js/').pop();
      (byFile[name] ||= []).push(e);
    }
  }
  const failures = [];
  for (const [name, why] of Object.entries(NOT_JUDGED)) console.log(`coverage: ${name} not judged: ${why}`);
  for (const name of gated(tracked())) {
    const source = fs.readFileSync(path.join(ROOT, 'site/static/js', name), 'utf8');
    const entries = (byFile[name] || []).filter((e) => e.source === source);
    const lines = uncoveredLines(source, covered(source, entries));
    const total = uncoveredLines(source, new Uint8Array(source.length)).length;
    console.log(`coverage: ${name} ${total - lines.length}/${total} lines run (${entries.length} load(s))${lines.length ? `; not run: ${lines.join(', ')}` : ''}`);
    if (lines.length) failures.push(`${name}: lines ${lines.join(', ')} never ran`);
  }
  if (failures.length) throw new Error(`coverage gate:\n  ${failures.join('\n  ')}`);
}
