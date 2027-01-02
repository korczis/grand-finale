// A Playwright reporter that names, after the suite, each test that used more than two thirds of its
// own time limit. A hosted runner can be twice as slow as the last one, so such a test is the next
// to fail with no fault in it (I0538). It warns and never fails a run.
const SHARE = 2 / 3;

/** The tests over the share, the closest to its limit first: [{ share, seconds, limit, name }]. A
 *  test without a limit (0) is left out, and of several tries the longest counts. */
export function near(tests) {
  const all = tests.filter((t) => t.timeout > 0).map((t) => {
    const ms = Math.max(0, ...t.results.map((r) => r.duration));
    return { share: ms / t.timeout, seconds: ms / 1000, limit: t.timeout / 1000, name: t.titlePath().filter(Boolean).join(' › ') };
  });
  return all.filter((t) => t.share > SHARE).sort((a, b) => b.share - a.share);
}

export default class NearLimit {
  constructor({ write = (text) => process.stdout.write(text), ci = process.env.GITHUB_ACTIONS === 'true' } = {}) {
    Object.assign(this, { write, ci });
  }

  onBegin(_config, suite) { this.suite = suite; }

  onEnd() {
    const found = near(this.suite.allTests());
    if (!found.length) return;
    const said = `${found.length} test(s) used more than two thirds of their time limit; split them before a slow runner fails them`;
    // GitHub shows the one line on the run's page; the names stand in the log under it.
    this.write(`\n${this.ci ? '::warning title=Near the time limit::' : 'near-limit: '}${said}\n`);
    for (const t of found) this.write(`  ${t.seconds.toFixed(1)} s of ${t.limit} s: ${t.name}\n`);
  }

  printsToStdio() { return false; }
}
