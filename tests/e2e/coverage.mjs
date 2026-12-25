// The coverage gate for the site's own scripts. Each test writes the V8 coverage of every load of
// site/static/js/gf-sim.js (and site.js); a byte counts as run when any load ran it (union across
// loads and tests). A line is run when its first non-blank byte ran. GATED files must have every
// executable line run, except the exemptions below, each with its reason, listed on every run.
import fs from 'node:fs';
import path from 'node:path';
import { COVERAGE_DIR, LIVE, ROOT } from './fixtures.mjs';

// Each file by its path under site/static/js. The capability modules are found on disk (ADR 0025),
// so a new module is judged without a line here, and so is the module that composes them.
const MODULES = fs.readdirSync(path.join(ROOT, 'site/static/js/capabilities'))
  .filter((f) => f.endsWith('.js')).sort().map((f) => `capabilities/${f}`);
const GATED = ['gf-sim.js', 'gf-atlas.js', 'gf-graph.js', 'gf-keys.js', 'gf-session.js', 'gf-form.js', 'gf-wasm.js', 'gf-tools.js', 'gf-webmcp.js', 'gf-console.js', 'gf-second-opinion.js', 'gf-lesson.js',
  'gf-table.js', ...MODULES, 'gen/capabilities.js'];
const REPORTED = ['site.js'];
const EXEMPT = {
  'gf-sim.js': [],
  'gf-atlas.js': [],
  'gf-graph.js': [],
  'gf-keys.js': [],
  'gf-session.js': [],
};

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
  for (const name of [...GATED, ...REPORTED]) {
    const source = fs.readFileSync(path.join(ROOT, 'site/static/js', name), 'utf8');
    const entries = (byFile[name] || []).filter((e) => e.source === source);
    const lines = uncoveredLines(source, covered(source, entries));
    const exempt = (EXEMPT[name] || []);
    for (const x of exempt) console.log(`coverage: ${name}:${x.line} exempt: ${x.because}`);
    const missing = lines.filter((l) => !exempt.some((x) => x.line === l));
    const total = uncoveredLines(source, new Uint8Array(source.length)).length;
    console.log(`coverage: ${name} ${total - lines.length}/${total} lines run (${entries.length} load(s))${missing.length ? `; not run: ${missing.join(', ')}` : ''}`);
    if (GATED.includes(name) && missing.length) failures.push(`${name}: lines ${missing.join(', ')} never ran`);
  }
  if (failures.length) throw new Error(`coverage gate:\n  ${failures.join('\n  ')}`);
}
