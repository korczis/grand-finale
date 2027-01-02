// Runs a program that reads its input, from a file, within a time limit that names the call.
//
// spawnSync's own `input` goes through a socket, and on macOS its end is now and then lost: in 6 of
// 1,054,685 calls of `/bin/cat` on a busy machine (Darwin 25.5, Node 24.8, 2027-01-02) the child had
// every byte and waited for ever. In the two of them that were traced, Node had shut its side down
// and the system had answered 0; nobody else held the socket. The end of a file needs no such
// signal (none of 355,399 calls hung).
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/** What spawnSync returns. A call that did not run or did not end in `timeout` ms throws with its
 *  name, and with `strict` so does one that failed. */
export function fed(program, args, input, { timeout = 120_000, strict = false, ...options } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gf-fed-'));
  const file = path.join(dir, 'input');
  let fd;
  try {
    fs.writeFileSync(file, input, { mode: 0o600 });
    fd = fs.openSync(file, 'r');
    const ran = spawnSync(program, args, {
      encoding: 'utf8', maxBuffer: 1 << 26, ...options, timeout, killSignal: 'SIGKILL', stdio: [fd, 'pipe', 'pipe'],
    });
    const call = [path.basename(program), ...args].join(' ').slice(0, 300);
    if (ran.error?.code === 'ETIMEDOUT') throw new Error(`no end within ${timeout / 1000} s: ${call}`);
    if (ran.error) throw new Error(`${ran.error.message}: ${call}`);
    if (strict && ran.status !== 0) throw new Error(`exit ${ran.status}: ${call}\n${ran.stderr}`);
    return ran;
  } finally {
    if (fd !== undefined) fs.closeSync(fd);
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
