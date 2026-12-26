#!/usr/bin/env node
// AlgoGlyph's own server, built for the browser (I0501): the module that answers the MCP tools
// `algoglyph_*`, compiled from the sources cargo already holds at the revision Cargo.toml pins, with
// AlgoGlyph's lockfile and the flags of its scripts/wasm.sh. Nothing is downloaded ready-made and
// the site asks no other host for it. The API page loads it when a reader asks for a second opinion.
//
//   node scripts/algoglyph-lab.mjs <out.wasm>
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

// A test gives a tree of its own.
const ROOT = process.env.GF_ROOT || path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
// 1 GiB, as in AlgoGlyph's scripts/wasm.sh: a run that grows without end stops there, not the tab.
const MAX_MEMORY = 1073741824;

function cargo(argv, stdout) {
  const r = spawnSync('cargo', argv, {
    cwd: ROOT, encoding: 'utf8', stdio: ['ignore', stdout, 'inherit'], maxBuffer: 1 << 28,
  });
  if (r.status !== 0) throw new Error(`cargo ${argv[0]} exited ${r.status}`);
  return r.stdout;
}

/** The root of the AlgoGlyph checkout cargo compiles from, out of `cargo metadata`. */
export function sourceOf(metadata) {
  const kernels = metadata.packages.find((p) => p.name === 'algoglyph-kernels');
  if (!kernels?.source?.startsWith('git+https://github.com/korczis/algoglyph?rev=')) {
    throw new Error('algoglyph-kernels does not come from the pinned AlgoGlyph repository');
  }
  return path.resolve(path.dirname(kernels.manifest_path), '../..');
}

/** Build the server from the pinned sources into `out`. */
export function build(out) {
  const source = sourceOf(JSON.parse(cargo(['metadata', '--format-version', '1', '--locked'], 'pipe')));
  const target = path.join(process.env.CARGO_TARGET_DIR || path.join(ROOT, 'target'), 'algoglyph-lab');
  cargo(['rustc', '--locked', '--manifest-path', path.join(source, 'Cargo.toml'), '-p', 'algoglyph-lab',
    '--lib', '--crate-type', 'cdylib', '--release', '--target', 'wasm32-unknown-unknown',
    '--target-dir', target, '--config', 'profile.release.strip=true',
    '--', '-C', `link-arg=--max-memory=${MAX_MEMORY}`], 'inherit');
  fs.mkdirSync(path.dirname(out), { recursive: true });
  fs.copyFileSync(path.join(target, 'wasm32-unknown-unknown/release/algoglyph_lab.wasm'), out);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) build(path.resolve(process.argv[2]));
