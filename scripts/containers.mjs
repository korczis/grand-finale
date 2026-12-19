#!/usr/bin/env node
// One container, and no width typed on an element (rule project.one-container): the layout of a
// page decides how wide a block is, so every page has one left and one right edge. This reads the
// templates and the stylesheet and refuses a width utility (`max-w-*`, `container`, `mx-auto`,
// `w-[...]`) or a `max-width` that registry/containers.toml does not name with its reason, a
// listed exception nothing uses any more, and a second definition of the container. It refuses the
// same way a part of a page put together by hand (`parts` below): a box, a title or the distance
// between two sections has one definition in the stylesheet, and a `<table>` is written only by the
// one table (rule project.tables-are-one-component).
// tests/e2e/layout.spec.mjs measures the same on the built pages.
//
//   node scripts/containers.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const LIST = 'registry/containers.toml';
const CSS = 'site/styles/app.css';
// `max-w-full` is no width: it only keeps a wide thing inside its column.
const UTILITY = /(?<![\w-])(?:[a-z0-9-]+:)*(?:max-w-(?!full\b)[^\s"'`]+|container|mx-auto|w-\[[^\s"'`]+\])(?![\w-])/g;

const files = (dir, ext) => fs.readdirSync(dir, { recursive: true }).map((f) => path.join(dir, f)).filter((f) => f.endsWith(ext)).sort();
const comments = (text) => text.replace(/\{#[\s\S]*?#\}|\/\*[\s\S]*?\*\//g, '');

/** Every width a template's class attributes type: `[file, utility]`. */
export const typed = (file, text) => [...comments(text).matchAll(/class="([^"]*)"/g)]
  .flatMap((m) => [...m[1].matchAll(UTILITY)].map((u) => [file, u[0]]));

/** Every `max-width` of the stylesheet that limits something: `[file, selector]`. */
export const limited = (file, text) => [...comments(text).matchAll(/([^{};]+)\{([^{}]*)\}/g)]
  .filter(([, , body]) => /(?<![\w-])max-width:(?!\s*(?:100%|none))/.test(body))
  .map(([, selector]) => [file, selector.trim()]);

/** The one template that may write a `<table>`. */
export const TABLE = 'site/templates/gf/parts/table.html';

const BY_HAND = [
  // [what is refused, when a tag is one, what to use]
  ['box', (tag, has) => has(/^rounded-base$/) && has(/^border$/) && has(/^bg-neutral-primary(-soft)?$/) && has(/^p-[456]$/), 'gf-panel or gf-card'],
  ['corner', (tag, has) => has(/^rounded-(?:md|lg|[2-4]?xl)$/), 'rounded-base'],
  ['title', (tag, has) => /^h[12]$/.test(tag) && !has(/^(?:gf-(?:title|h2|h2-box|heading|hero-title)|sr-only)$/), 'gf-title, gf-h2, gf-h2-box or gf-heading'],
  ['distance', (tag, has) => tag === 'section' && has(/^m[tb]-(?:8|9|1\d|20)$/), 'gf-section'],
  ['offset', (tag, has) => has(/^scroll-mt-/), 'nothing: the root\'s scroll padding already keeps a target clear of the navbar'],
  // A class name outside the quotes of a binding is an expression, and the page's script stops on it.
  ['binding', (tag, has, whole) => /\s:class="gf-/.test(whole), 'a quoted class in the binding, or class='],
  // Rule project.tables-are-one-component: a grid of facts is a model drawn by the one table.
  ['table', (tag) => tag === 'table', `a model of xtask/src/table.rs drawn by ${TABLE}`],
];

/** Every part of a page a template puts together from utilities: `[file, part, what to use]`. */
export const parts = (file, text) => [...comments(text).matchAll(/<([a-z][a-z0-9]*)\b(?:[^<>"]|"[^"]*")*>/g)]
  .flatMap(([tag, name]) => {
    const classes = (tag.match(/(?<![\w:-])class="([^"]*)"/)?.[1] ?? '').split(/\s+/);
    return BY_HAND.filter(([part, is]) => is(name, (re) => classes.some((c) => re.test(c)), tag) && !(part === 'table' && file === TABLE))
      .map(([part, , use]) => [file, part, use]);
  });

export function check(root = ROOT) {
  const exceptions = parse(fs.readFileSync(path.join(root, LIST), 'utf8')).exception ?? [];
  const css = fs.readFileSync(path.join(root, CSS), 'utf8');
  const templates = files(path.join(root, 'site/templates'), '.html').map((f) => [path.relative(root, f), fs.readFileSync(f, 'utf8')]);
  const found = [
    ...templates.flatMap(([f, text]) => typed(f, text)),
    ...limited(CSS, css),
  ];
  const key = (file, what) => `${file} ${what}`;
  const used = new Set(found.map(([f, w]) => key(f, w)));
  const byHand = new Set(templates.flatMap(([f, text]) => parts(f, text)).map(([f, part]) => key(f, part)));
  const listed = new Set(exceptions.map((e) => key(e.file, e.what)));
  const defined = [...comments(css).matchAll(/\.gf-container\s*\{/g)].length;
  return [
    ...new Set(templates.flatMap(([f, text]) => parts(f, text)).filter(([f, part]) => !listed.has(key(f, part))).map(([f, part, use]) => `${f}: a ${part} put together by hand; use ${use}`)),
    ...[...used].filter((k) => !listed.has(k)).map((k) => `${k}: a width typed on an element; give the block a column of a grid, or name it in ${LIST} with its reason`),
    ...[...listed].filter((k) => !used.has(k) && !byHand.has(k)).map((k) => `${k}: listed in ${LIST}, but nothing uses it`),
    ...exceptions.filter((e) => !(e.why?.length >= 20)).map((e) => `${key(e.file, e.what)}: the exception gives no reason`),
    ...(defined === 1 ? [] : [`${CSS}: .gf-container is defined ${defined} times, not once`]),
  ];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const problems = check(process.argv[2]);
  problems.forEach((p) => console.error(`containers: ${p}`));
  if (problems.length) process.exit(1);
  console.log('containers: one container, and every width is the layout\'s');
}
