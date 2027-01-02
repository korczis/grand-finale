#!/usr/bin/env node
// Every page under site/content carries front matter that site/front-matter.schema.json accepts,
// plus what no schema can state about one page alone: no two pages share a title tag,
// description, social card or card text; a page's language counterpart exists and points back;
// the card is in the page's own language. Generated and hand-written pages are judged alike, so
// a new page is held to the same bar the moment it exists. Writes nothing; exits 1 on a finding.
// Rule: .ai/repo/rules/project/every-page-has-schema-front-matter.v1.md.
//   node scripts/front-matter.mjs            check site/content
//   node scripts/front-matter.mjs --index    check site/content as staged (the pre-commit hook)
//   node scripts/front-matter.mjs <dir>      check another content tree (the tests' fixtures)
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { parse } from 'smol-toml';
import { fed } from './fed.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const SCHEMA = path.join(ROOT, 'site/front-matter.schema.json');

/** Every Markdown file under `dir`, sorted, relative to it. */
export function pages(dir) {
  const out = [];
  const walk = (d) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.name.endsWith('.md')) out.push(path.relative(dir, p));
    }
  };
  walk(dir);
  return out.sort();
}

/** The TOML front matter of one page, or a finding. */
export function frontMatter(text) {
  const m = /^\+\+\+\r?\n([\s\S]*?)\r?\n\+\+\+/.exec(text);
  if (!m) return { error: 'no TOML front matter (+++ ... +++) at the top' };
  try {
    return { data: parse(m[1]) };
  } catch (e) {
    return { error: `front matter is not TOML: ${e.message.split('\n')[0]}` };
  }
}

/** Every finding over a content tree, as "file: message" strings. */
export function check(dir) {
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  const validate = ajv.compile(JSON.parse(fs.readFileSync(SCHEMA, 'utf8')));
  const findings = [];
  const seen = { title_tag: new Map(), description: new Map(), og_image: new Map(), og_alt: new Map(), path: new Map() };
  const byPath = new Map();
  const files = pages(dir);
  if (files.length === 0) findings.push(`${dir}: no pages`);
  for (const f of files) {
    const fm = frontMatter(fs.readFileSync(path.join(dir, f), 'utf8'));
    if (fm.error) {
      findings.push(`${f}: ${fm.error}`);
      continue;
    }
    const d = fm.data;
    if (!validate(d)) {
      for (const e of validate.errors) {
        const at = e.instancePath || '/';
        const extra = e.params.additionalProperty ? ` '${e.params.additionalProperty}'` : '';
        findings.push(`${f}: ${at} ${e.message}${extra}`);
      }
      continue;
    }
    const x = d.extra;
    if (x.lang === x.alt_lang) findings.push(`${f}: alt_lang equals lang (${x.lang})`);
    if (!x.og_image.startsWith(`social/${x.lang}/`)) findings.push(`${f}: social card ${x.og_image} is not in the page's language (${x.lang})`);
    const keyed = { title_tag: x.title_tag, description: d.description, og_image: x.og_image, og_alt: x.og_alt, path: x.path };
    for (const [k, v] of Object.entries(keyed)) {
      const prev = seen[k].get(v);
      if (prev) findings.push(`${f}: the same ${k} as ${prev}`);
      else seen[k].set(v, f);
    }
    byPath.set(x.path, { file: f, alt: x.alt });
  }
  for (const [p, { file, alt }] of byPath) {
    const other = byPath.get(alt);
    if (!other) findings.push(`${file}: language counterpart ${alt || '/'} is no page`);
    else if (other.alt !== p) findings.push(`${file}: counterpart ${other.file} points to ${other.alt || '/'}, not back to ${p || '/'}`);
  }
  return { files: files.length, findings };
}

/** The staged site/content, written to a fresh directory, so another worker's unstaged files
 * never judge a commit. Only the pages are written, never the rest of the index, and `main`
 * removes them with its verdict: each commit once left a whole checkout of the repository in the
 * temp folder (976 of them, 16 GiB by du, on 2026-12-19). */
export function staged(repo = ROOT) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-front-matter-'));
  try {
    const pages = execFileSync('git', ['ls-files', '-z', '--', 'site/content'], { cwd: repo, stdio: 'pipe' });
    fed('git', ['checkout-index', '-f', '-z', '--stdin', `--prefix=${dir}/`], pages, { cwd: repo, strict: true });
  } catch (e) {
    // A copy that could not be made is not left behind either.
    fs.rmSync(dir, { recursive: true, force: true });
    throw e;
  }
  return path.join(dir, 'site/content');
}

/** The command line: prints the verdict and returns the exit code. */
export function main(args, log = console.log, err = console.error) {
  const index = args[0] === '--index';
  const dir = index ? staged() : path.resolve(args[0] ?? path.join(ROOT, 'site/content'));
  try {
    const { files, findings } = check(dir);
    if (findings.length) {
      err(`front-matter: ${findings.length} finding(s) over ${files} page(s):`);
      for (const f of findings) err(`  ${f}`);
      return 1;
    }
    log(`front-matter: ${files} page(s), every front matter matches site/front-matter.schema.json, titles, descriptions and cards unique`);
    return 0;
  } finally {
    // The staged copy is this run's alone: it goes with the verdict, whichever it is.
    if (index) fs.rmSync(path.resolve(dir, '../..'), { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
