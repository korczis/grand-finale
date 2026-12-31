#!/usr/bin/env node
// The terminal session of the README's animated picture, recorded: every command of
// scripts/terminal-session.json is run in this checkout exactly as it is shown, and what it printed
// becomes the session's lines. Nothing is typed by hand. A long output is cut where the picture
// says so ("… 19 more lines"), a long line ends in "…", and a command that fails is no recording.
//
//   node scripts/terminal-record.mjs           run the commands and write the lines
//   node scripts/terminal-record.mjs --check   run them and exit 1 when they print something else;
//                                              what they print now is then on standard output
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

// A test gives a tree of its own.
const ROOT = process.env.GF_ROOT || path.resolve(import.meta.dirname, '..');
const FILE = path.join(ROOT, 'scripts/terminal-session.json');
// What fits on one line of the picture (scripts/illustrations.mjs, 960 px).
export const WIDTH = 92;

const fitted = (line) => ([...line].length > WIDTH ? `${[...line].slice(0, WIDTH - 1).join('')}…` : line);

/** The lines of one command's output: its first `head`, its last `tail`, and how many were left out. */
export function shown(output, { head, tail }) {
  const all = output.split('\n').map((l) => l.trimEnd()).filter(Boolean);
  const out = (lines) => lines.map((l) => ({ kind: 'out', text: fitted(l) }));
  const left = all.length - head - tail;
  if (left <= 0) return out(all);
  const cut = { kind: 'cut', text: `… ${left} more ${left === 1 ? 'line' : 'lines'}` };
  return [...out(all.slice(0, head)), cut, ...out(tail ? all.slice(-tail) : [])];
}

/** Runs one command as a person would, in the checkout; what it printed on standard output. */
function printed({ run }) {
  const r = spawnSync(run, { cwd: ROOT, shell: true, encoding: 'utf8', maxBuffer: 1 << 26 });
  if (r.status !== 0) throw new Error(`terminal-record: '${run}' ended with ${r.status}: ${r.stderr.trim()}`);
  return r.stdout;
}

const session = JSON.parse(fs.readFileSync(FILE, 'utf8'));
const lines = session.commands.flatMap((c) => [{ kind: 'cmd', text: c.run }, ...shown(printed(c), c)]);
const rows = (list) => list.map((x) => `    ${JSON.stringify(x)}`).join(',\n');
const now = `{\n  "description": ${JSON.stringify(session.description)},\n  "title": ${JSON.stringify(session.title)},\n  "commands": [\n${rows(session.commands)}\n  ],\n  "lines": [\n${rows(lines)}\n  ]\n}\n`;
if (!process.argv.includes('--check')) {
  fs.writeFileSync(FILE, now);
  console.log(`terminal-record: ${lines.length} lines of ${session.commands.length} commands written`);
} else {
  const at = lines.findIndex((l, i) => JSON.stringify(l) !== JSON.stringify(session.lines[i]));
  const n = at < 0 && lines.length !== session.lines.length ? lines.length : at;
  if (n >= 0) {
    console.error(`terminal-record: line ${n + 1} is recorded as ${JSON.stringify(session.lines[n]?.text)} and is now ${JSON.stringify(lines[n]?.text)}; run node scripts/terminal-record.mjs and node scripts/illustrations.mjs`);
    process.stdout.write(now);
    process.exitCode = 1;
  } else console.log('terminal-record --check: the commands print what the picture shows');
}
