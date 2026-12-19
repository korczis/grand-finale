#!/usr/bin/env node
// What a thing consists of and how its parts connect is one component (rule
// project.composition-is-one-component, I0237): site/templates/gf/parts/composition.html, with the
// drawing, the tree and the table of one projection that cargo xtask gen writes through the
// Topology trait of xtask/src/topology.rs. This reads the templates and refuses, anywhere else, a
// drawing included by hand (gf/parts/graph.html), a projection read by hand (load_data of a graph),
// and a list of parts or connections typed in a template (a loop over a projection's nodes or
// edges). The editor's form over the plan being edited (`plan.nodes`) is a plan, not a projection.
// tests/e2e/composition.spec.mjs proves the component on the built pages.
//
//   node scripts/composition.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const COMPONENT = 'site/templates/gf/parts/composition.html';
export const DRAWING = 'gf/parts/graph.html';

const comments = (text) => text.replace(/\{#[\s\S]*?#\}/g, '');

const BY_HAND = [
  // [what is refused, how it is found]
  ['drawing', new RegExp(`\\{%-?\\s*include\\s+"${DRAWING}"`)],
  ['projection', /load_data\(\s*path\s*=\s*[^)]*graph/],
  ['list of parts', /\{%-?\s*for\s+[\w, ]+\s+in\s+[^%]*\.(?:nodes|edges)\b[^%]*%\}/],
  ['list of parts', /x-for="[^"]*\b(?:graph|topology|g)\.(?:nodes|edges)\b[^"]*"/],
  ['list of parts', /x-for="[^"]*\.edges\b[^"]*"/],
];

/** What a template other than the component does by hand: `[file, what]`, once per kind. */
export const byHand = (file, text) => {
  const code = comments(text);
  return [...new Set(BY_HAND.filter(([, re]) => re.test(code)).map(([what]) => what))].map((what) => [file, what]);
};

const files = (dir) => fs.readdirSync(dir, { recursive: true }).map((f) => path.join(dir, f)).filter((f) => f.endsWith('.html')).sort();

export function check(root = ROOT) {
  const templates = files(path.join(root, 'site/templates')).map((f) => [path.relative(root, f), fs.readFileSync(f, 'utf8')]);
  const component = templates.find(([f]) => f === COMPONENT);
  const drawn = component ? comments(component[1]).match(new RegExp(`include\\s+"${DRAWING}"`, 'g'))?.length ?? 0 : 0;
  return [
    ...templates.filter(([f]) => f !== COMPONENT).flatMap(([f, text]) => byHand(f, text))
      .map(([f, what]) => `${f}: a ${what} by hand; show parts and connections through ${COMPONENT}`),
    ...(component ? [] : [`${COMPONENT}: missing`]),
    ...(component && drawn !== 1 ? [`${COMPONENT}: includes ${DRAWING} ${drawn} times, not once`] : []),
  ];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const problems = check(process.argv[2]);
  problems.forEach((p) => console.error(`composition: ${p}`));
  if (problems.length) process.exit(1);
  console.log('composition: every part and connection is shown by the one component');
}
