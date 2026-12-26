// The site's tools in the browser: fetched once, run by gf-tools.js, and offered to the browser's
// agent where it has WebMCP (window.toolManager, the WebMCP draft of 2026-12-16). base.html loads
// this module only in such a browser; the API page loads it for its console when a tool is first
// used. The engine and the data are fetched when a tool is called.
import { toolbox } from './gf-tools.js';
import { engineFrom } from './gf-wasm.js';

const { lang } = document.body.dataset;
// data-base is relative (scripts/relativize.mjs); this module's fetch needs it absolute (I0490).
const base = new URL(document.body.dataset.base || './', document.baseURI).href;
const kept = new Map();

async function load(path, as) {
  const r = await fetch(base + path);
  if (!r.ok) throw new Error(`${path}: HTTP ${r.status}`);
  return r[as]();
}

// Each file once; a failed load is forgotten, so the next call asks again.
function once(key, make) {
  if (!kept.has(key)) kept.set(key, make().catch((e) => { kept.delete(key); throw e; }));
  return kept.get(key);
}

const read = (path) => once(path, () => load(path, 'json'));
const engine = () => once('engine', async () => engineFrom(await load('wasm/gf_wasm.wasm', 'arrayBuffer')));

// The tools one surface offers: the API page's console or the browser's agent (WebMCP).
export const tools = (surface) => once(`tools:${surface}`, async () => toolbox({ registry: await read(`api/v1/${lang}/tools.json`), read, engine, surface }));
// What the console fills a form with: a plan, and a connector's binding made for it.
const samples = {
  plan: () => read('sim/plan.json'),
  binding: async () => (await read('gen/bindings/email-check-in.json')).binding,
};
export const sample = (name) => samples[name]();

// A second opinion on a report of validate_plan, by AlgoGlyph's own server run here (I0501).
const second = () => once('second', () => import('./gf-second-opinion.js'));
const algoglyph = () => once('algoglyph', async () => (await second()).serverFrom(await load('wasm/algoglyph_lab.wasm', 'arrayBuffer')));
export async function secondOpinion(report) {
  const { compare, verdictOf } = await second();
  const rows = compare(report, await algoglyph());
  return { rows, verdict: verdictOf(rows) };
}

// How many tools the browser took, or null where it has no WebMCP.
export const offer = () => once('offer', async () => {
  const manager = window.toolManager;
  if (!manager) return null;
  const registering = (async () => {
    const box = await tools('webmcp');
    await Promise.all(box.tools.map((t) => manager.registerTool({
      name: t.name,
      execute: (input, options) => box.call(t.name, input, options),
      naturalLanguageProperties: {
        title: t.title,
        description: t.description,
        inputSchema: t.inputSchema,
        outputSchema: t.outputSchema,
        annotations: {
          readOnlyHint: t.annotations.readOnlyHint,
          consequentialHint: t.annotations.consequentialHint,
          untrustedContentHint: t.annotations.untrustedContentHint,
        },
      },
    })));
    return box.tools.length;
  })();
  manager.waitForToolsUntil(registering);
  return registering;
});
