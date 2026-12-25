#!/usr/bin/env node
// What a reader can learn about each AlgoGlyph algorithm this site uses (I0510): its goals and
// exercises in Czech and English, and what stands behind it, read from the packages at the revision
// Cargo.toml pins. The algorithms are those registry/architecture.toml names; nothing else lists
// them. Writes site/static/algorithms.json, which the ecosystem page shows and anyone may fetch, and
// the table of the same algorithms in the wiki page of the dependencies.
//
//   node scripts/algoglyph-lessons.mjs --algoglyph <checkout> [--check]
//
// With --check it writes nothing and exits 1 when either is not what the pinned packages say. A
// package without a goal, an exercise, its Czech text, a reference case or a judged property is
// refused by name: an algorithm nobody can learn or check here is not used here.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { algorithmNodes, pinnedRevision } from './algoglyph-conformance.mjs';

export const SCHEMA = 'grand-finale.algorithms/v1';
export const FILE = 'site/static/algorithms.json';
export const WIKI = 'docs/wiki/Ecosystem-Dependencies.md';
export const HOME = 'https://korczis.github.io/algoglyph/';
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** The `## key` sections of a package's text in one language, in their order. */
export function units(markdown) {
  const body = markdown.replace(/^---\n[\s\S]*?\n---\n/, '');
  return new Map(body.split(/^## /m).slice(1).map((s) => {
    const end = s.indexOf('\n');
    return [s.slice(0, end).trim(), s.slice(end + 1).trim()];
  }));
}

/** The package's first reference case, to be run in the page: the stated answer and how far a number may lie. */
export function example({ id, input, expect }) {
  const [slack, stated] = [true, false].map((s) => Object.entries(expect).filter(([k]) => k.startsWith('tolerance') === s));
  return { id, input, expect: Object.fromEntries(stated), within: slack[0]?.[1] ?? 0 };
}

/** One algorithm as its package teaches it, or the parts it lacks. */
export function lesson(id, read) {
  const contract = JSON.parse(read(`algorithms/${id}/contract.json`));
  const cases = JSON.parse(read(`algorithms/${id}/cases.json`));
  const cs = units(read(`algorithms/${id}/i18n/cs.md`));
  const title = /^title: *(.+)$/m.exec(read(`algorithms/${id}/README.md`))?.[1].replace(/^(["'])(.*)\1$/, '$2');
  const { objectives = [], exercises = [] } = contract.declarations.pedagogy ?? {};
  const goals = [...cs].filter(([k]) => k.startsWith('objective.')).map(([, text]) => text);
  const judged = contract.declarations.contract.properties.length;
  const tried = cases.cases.length + (cases.refused ?? []).length;
  const lacks = [
    !title && 'an English title', !cs.get('title') && 'a Czech title',
    !objectives.length && 'a goal', goals.length !== objectives.length && 'every goal in Czech',
    !exercises.length && 'an exercise',
    ...exercises.filter((x) => !cs.get(`exercise.${x.id}`)).map((x) => `the exercise ${x.id} in Czech`),
    !cases.cases.length && 'a reference case', !judged && 'a judged property',
  ].filter(Boolean);
  if (lacks.length) throw new Error(`${id} lacks ${lacks.join(', ')}`);
  const editor = `${HOME}#/ide/${id}`;
  return {
    id, url: `${HOME}#/p/${id}`, editor, tool: `algoglyph_${id}`, cases: tried, properties: judged,
    example: example(cases.cases[0]),
    cs: { title: cs.get('title'), goals },
    en: { title, goals: objectives },
    exercises: exercises.map((x) => ({
      id: x.id, url: `${editor}?ex=${x.id}`, cs: cs.get(`exercise.${x.id}`), en: x.prompt,
    })),
  };
}

/** The whole file for the algorithms the architecture pages name, in the order they name them. */
export function lessons({ architecture, revision, read }) {
  const ids = [...new Set(algorithmNodes(architecture).map((n) => n.algorithm))];
  const found = [];
  const errors = [];
  for (const id of ids) {
    try { found.push(lesson(id, read)); } catch (e) { errors.push(e.message); }
  }
  if (errors.length) throw new Error(`not to be learned at the pinned revision:\n  ${errors.join('\n  ')}`);
  return `${JSON.stringify({ schema: SCHEMA, revision, algorithms: found }, null, 2)}\n`;
}

const BEGIN = '<!-- algorithms:begin (scripts/algoglyph-lessons.mjs) -->';
const END = '<!-- algorithms:end -->';

/** The wiki page with its table of the algorithms in use: what each does here and its lesson. */
export function wiki(text, architecture, algorithms) {
  const [from, to] = [text.indexOf(BEGIN), text.indexOf(END)];
  if (from < 0 || to < from) throw new Error(`${WIKI} has no place for the algorithms: ${BEGIN} ... ${END}`);
  const nodes = parse(architecture).page.flatMap((p) => p.node ?? []);
  const rows = algorithms.map((a) => {
    const uses = nodes.filter((n) => n.algorithm === a.id).map((n) => n.en).join('; ');
    return `| [${a.en.title}](${a.url}) | ${uses} | [exercises: ${a.exercises.length}](${a.editor}) | ${a.cases} | ${a.properties} |`;
  });
  return `${text.slice(0, from)}${BEGIN}\n| Algorithm | What it does here | To try | Reference cases | Judged properties |\n|---|---|---|---|---|\n${rows.join('\n')}\n${text.slice(to)}`;
}

/** Write or check both files; the exit code. */
export function main(argv, { root = ROOT, log = console.log, warn = console.error } = {}) {
  const at = argv.indexOf('--algoglyph');
  const home = at < 0 ? '' : argv[at + 1];
  if (!home) { warn('usage: node scripts/algoglyph-lessons.mjs --algoglyph <checkout> [--check]'); return 1; }
  const own = (p) => fs.readFileSync(path.join(root, p), 'utf8');
  const revision = pinnedRevision(own('Cargo.toml'));
  const head = execFileSync('git', ['-C', home, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  if (head !== revision) { warn(`${home} is at ${head}, Cargo.toml pins ${revision}`); return 1; }
  let files;
  try {
    const architecture = own('registry/architecture.toml');
    const text = lessons({
      architecture, revision,
      read: (p) => fs.readFileSync(path.join(home, p), 'utf8'),
    });
    files = { [FILE]: text, [WIKI]: wiki(own(WIKI), architecture, JSON.parse(text).algorithms) };
  } catch (e) { warn(e.message); return 1; }
  const stale = Object.keys(files).filter((f) => !fs.existsSync(path.join(root, f)) || own(f) !== files[f]);
  if (argv.includes('--check') && stale.length) {
    warn(`not what the pinned AlgoGlyph says: ${stale.join(', ')}; run node scripts/algoglyph-lessons.mjs --algoglyph <checkout>`);
    return 1;
  }
  for (const f of stale) fs.writeFileSync(path.join(root, f), files[f]);
  log(`${FILE}, ${WIKI}: ${JSON.parse(files[FILE]).algorithms.length} algorithms at ${revision.slice(0, 8)}`);
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = main(process.argv.slice(2));
}
