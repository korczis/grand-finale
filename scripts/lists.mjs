#!/usr/bin/env node
// One list (rule project.lists-are-one-component): an index of things the site has pages for is
// drawn by gf/parts/collection.html, or its items by gf/parts/list_item.html, never by a grid of
// cards typed again in a template. This reads the templates and refuses a list typed by hand (a
// `<ul>` or `<ol>` laid out as a grid whose items, from a loop, each link to a page of the site)
// that registry/lists.toml does not name with its reason, and an entry of that file that names
// more lists than its template still holds, so the exceptions only shrink.
//
//   node scripts/lists.mjs            (GF_LISTS_ROOT=<dir> judges another tree, for its test)
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const LIST = 'registry/lists.toml';
const TEMPLATES = 'site/templates';
/** The component itself draws lists. */
const OWN = new Set(['gf/parts/collection.html', 'gf/parts/list_item.html']);

/** The template without its comments; a comment keeps its lines, so a finding names the real line. */
const comments = (text) => text.replace(/\{#[\s\S]*?#\}/g, (c) => c.replace(/[^\n]/g, ''));

/** Every list typed by hand in a template: a grid `<ul>`/`<ol>` whose loop links each item to a
 * page of the site (`{{ base }}{{ <item>.path }}`) without the one item component. */
export function typedLists(text) {
  const out = [];
  const source = comments(text);
  const open = /<(ul|ol)\b[^>]*class="[^"]*\bgrid\b[^"]*"[^>]*>/g;
  for (const m of source.matchAll(open)) {
    const tag = m[1];
    // The list's own body, to its closing tag, counting nested lists of the same kind.
    let depth = 1;
    let at = m.index + m[0].length;
    const re = new RegExp(`<${tag}\\b|</${tag}>`, 'g');
    re.lastIndex = at;
    let end = source.length;
    for (let t = re.exec(source); t; t = re.exec(source)) {
      depth += t[0].startsWith('</') ? -1 : 1;
      if (depth === 0) { end = t.index; break; }
    }
    const body = source.slice(at, end);
    at = end;
    const loops = /\{%-?\s*for\s+(\w+)\s+in\b/.exec(body);
    if (!loops) continue;
    const linked = new RegExp(`href="\\{\\{ base \\}\\}\\{\\{ ${loops[1]}\\.path \\}\\}"`).test(body);
    if (linked && !body.includes('gf/parts/list_item.html')) out.push(source.slice(0, m.index).split('\n').length);
  }
  return out;
}

/** The findings for templates `{file: text}` against the exceptions `{file: {lists, because}}`. */
export function judge(templates, exempt) {
  const faults = [];
  for (const [file, text] of Object.entries(templates)) {
    if (OWN.has(file)) continue;
    const lines = typedLists(text);
    const allowed = exempt[file]?.lists ?? 0;
    if (lines.length > allowed) faults.push(`${file}: ${lines.length} list(s) typed by hand at line(s) ${lines.join(', ')}, ${allowed} allowed; draw it with gf/parts/collection.html or gf/parts/list_item.html`);
    if (lines.length < allowed) faults.push(`${LIST}: ${file} is allowed ${allowed} list(s) and holds ${lines.length}; lower the number`);
  }
  for (const [file, e] of Object.entries(exempt)) {
    if (!(file in templates)) faults.push(`${LIST}: ${file} does not exist`);
    if (!e.because || !String(e.because).trim()) faults.push(`${LIST}: ${file} gives no reason`);
  }
  return faults;
}

export function read(root = ROOT) {
  const dir = path.join(root, TEMPLATES);
  const templates = {};
  for (const f of fs.readdirSync(dir, { recursive: true }).filter((f) => f.endsWith('.html')).sort()) {
    templates[f.split(path.sep).join('/')] = fs.readFileSync(path.join(dir, f), 'utf8');
  }
  const exempt = {};
  for (const e of parse(fs.readFileSync(path.join(root, LIST), 'utf8')).exempt ?? []) exempt[e.file] = e;
  return { templates, exempt };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { templates, exempt } = read(process.env.GF_LISTS_ROOT || ROOT);
  const faults = judge(templates, exempt);
  for (const f of faults) console.error(`lists: ${f}`);
  if (faults.length) process.exit(1);
  const left = Object.values(exempt).reduce((n, e) => n + e.lists, 0);
  console.log(`lists: every index is the one list; ${left} typed list(s) left in ${LIST}`);
}
