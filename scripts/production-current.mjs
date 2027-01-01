// Whether production serves the trunk (I0537), asked every day by .github/workflows/daily.yml. The
// check after a deploy sees only deploys that ran: a cancelled one, one that failed or one that never
// started leaves the old site up and tells nobody. Here the served commit is compared with the
// trunk's own history, so the daily run turns red whatever the reason was.
//
//   node scripts/production-current.mjs     needs the trunk's history (a full checkout of main)
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { read } from './pages-address.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** How long a merged commit may wait for production. A deploy takes one to three hours, and several
 *  queue behind each other on a busy day. */
export const GRACE_HOURS = 24;

/** What is wrong, or nothing. `trunk` is the first-parent history, newest first, as {sha, at}. */
export function behind(served, trunk, now, grace = GRACE_HOURS) {
  const at = trunk.findIndex((c) => c.sha === served);
  if (at < 0) return `production serves '${served.slice(0, 60)}', which is no commit of the trunk`;
  if (at === 0) return '';
  // The commit that has waited the longest, not the newest: merges every hour hide nothing.
  const waiting = trunk[at - 1];
  const hours = Math.floor((now - Date.parse(waiting.at)) / 3_600_000);
  return hours < grace ? '' : `production serves ${served} and lacks ${at} commit(s) of the trunk; ${waiting.sha} has waited ${hours} h, at most ${grace} are allowed`;
}

/** The trunk's first-parent history of the checkout at `root`, newest first. */
export function history(root) {
  const text = execFileSync('git', ['-C', root, 'log', '--first-parent', '--format=%H %cI'], { encoding: 'utf8' });
  return text.trim().split('\n').map((line) => {
    const [sha, at] = line.split(' ');
    return { sha, at };
  });
}

/** The line to print and the exit code. */
export async function main(root = ROOT, fetchFn = fetch, now = Date.now()) {
  const { declared } = read(root);
  const answer = await fetchFn(`${declared}revision.txt?nocache=${now}`);
  if (!answer.ok) return { line: `${declared}revision.txt answers ${answer.status}`, code: 1 };
  const served = (await answer.text()).trim();
  const wrong = behind(served, history(root), now);
  return wrong ? { line: wrong, code: 1 } : { line: `production serves ${served}, current within ${GRACE_HOURS} h`, code: 0 };
}

/* The run as a command; main() above carries everything it decides and is tested in-process. */
/* node:coverage disable */
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { line, code } = await main();
  console.log(code ? `::error::${line}` : line);
  process.exit(code);
}
/* node:coverage enable */
