// "Run it here" in a lesson of the ecosystem page (I0510): the algorithm's own reference case, run by
// AlgoGlyph's module (wasm/algoglyph_lab.wasm, built from the pinned sources) in the reader's browser
// and compared with the answer the package states. The time is measured there and then, so no figure
// on the page can grow old. What runs is the package's teaching script, not the compiled kernel the
// engine uses. The module is fetched when a reader first asks.
const LEAST_RUNS = 5;
const BUDGET_MS = 300;

/** Is `got` the stated answer? Numbers may differ by `within`; the answer may say more than was stated. */
export function matches(got, stated, within = 0) {
  if (typeof stated === 'number') return typeof got === 'number' && Math.abs(got - stated) <= within;
  if (Array.isArray(stated)) return Array.isArray(got) && got.length === stated.length && stated.every((v, i) => matches(got[i], v, within));
  if (stated && typeof stated === 'object') return Boolean(got) && Object.keys(stated).every((k) => matches(got[k], stated[k], within));
  return got === stated;
}

/** Run one case through `ask`, again and again for a moment: the answer, whether it holds, the median time. */
export function tried({ tool, example: { input, expect, within } }, ask, now = () => performance.now()) {
  const times = [];
  const start = now();
  let got;
  do {
    const from = now();
    got = ask(tool, input);
    times.push(now() - from);
  } while (times.length < LEAST_RUNS || now() - start < BUDGET_MS);
  times.sort((a, b) => a - b);
  const answer = Object.fromEntries(Object.keys(expect).map((k) => [k, got[k]]));
  return { answer, same: matches(got, expect, within), ms: times[times.length >> 1], runs: times.length };
}

const kept = new Map();
// Each file once; a failed load is forgotten, so the next click asks again.
function once(path, make) {
  if (!kept.has(path)) {
    const url = new URL(path, new URL(document.body.dataset.base || './', document.baseURI));
    kept.set(path, fetch(url).then((r) => {
      if (!r.ok) throw new Error(`${path}: HTTP ${r.status}`);
      return make(r);
    }).catch((e) => { kept.delete(path); throw e; }));
  }
  return kept.get(path);
}

globalThis.document?.addEventListener('alpine:init', () => {
  window.Alpine.data('gfLesson', (id) => ({
    state: '',
    problem: '',
    asked: '',
    answer: '',
    ms: '',
    runs: 0,
    async run() {
      this.state = 'running';
      try {
        const [{ algorithms }, ask] = await Promise.all([
          once('algorithms.json', (r) => r.json()),
          once('wasm/algoglyph_lab.wasm', async (r) => (await import('./gf-second-opinion.js')).serverFrom(await r.arrayBuffer())),
        ]);
        const algorithm = algorithms.find((a) => a.id === id);
        const { answer, same, ms, runs } = tried(algorithm, ask);
        Object.assign(this, {
          asked: JSON.stringify(algorithm.example.input), answer: JSON.stringify(answer), runs,
          ms: new Intl.NumberFormat(document.body.dataset.lang, { maximumSignificantDigits: 2 }).format(ms),
          state: same ? 'same' : 'differs',
        });
      } catch (e) {
        Object.assign(this, { state: 'failed', problem: e.message });
      }
    },
  }));
});
