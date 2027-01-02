#!/usr/bin/env node
// Grand Finale's answers judged by AlgoGlyph's own oracles (I0485). Every node of
// registry/architecture.toml that names an `algorithm` is one AlgoGlyph package Grand Finale
// calls; for each such node and each fixture it reads, this step asks the engine (the built
// gf_wasm.wasm, as the site runs it), hands the same question to the package's oracle
// (src/contract/<algorithm>.mjs of an AlgoGlyph checkout at the revision Cargo.toml pins) and
// writes one row: agrees, disagrees, not_run with the reason, or not_applicable when the fixture
// itself asks the node nothing (read from the fixture before the adapter runs). The rows expected
// are derived (nodes × fixtures), so a node nothing can judge yet reads not_run, never absent.
//
//   node scripts/algoglyph-conformance.mjs --algoglyph <checkout> [--wasm <file>] [--site <dir>]
//     [--out <file>]
//
// Exit 0 whenever the rows were written, whatever they say: a disagreement is a row, not a
// crash. Exit 1 when the step itself cannot run (no engine, a checkout at another revision).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { parse } from 'smol-toml';
import { toolbox } from '../site/static/js/gf-tools.js';
import { seconds } from '../site/static/js/gf-second-opinion.js';
import { engineFrom } from '../site/static/js/gf-wasm.js';
import { PLAN_PROBES, SESSION_PROBES, judged, refusals } from './algoglyph-probes.mjs';

export { judged, refusals, seconds };
export const SCHEMA = 'grand-finale.algorithm-conformance/v1';
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const CERTIFIED = 'certified-by-potentials';

/** The AlgoGlyph revision Cargo.toml pins: the 40 hex digits after the repository's `rev`. */
export function pinnedRevision(cargoToml) {
  const m = /korczis\/algoglyph"\s*,\s*rev\s*=\s*"([0-9a-f]{40})"/.exec(cargoToml);
  if (!m) throw new Error('Cargo.toml pins no 40-digit revision of korczis/algoglyph');
  return m[1];
}

/** Every node of every architecture page that names the AlgoGlyph package it calls. */
export function algorithmNodes(architectureToml) {
  return (parse(architectureToml).page ?? [])
    .flatMap((p) => (p.node ?? []).filter((n) => n.algorithm))
    .map(({ id, algorithm, source }) => ({ id, algorithm, source }));
}

const listed = (dir, suffix) => (root) => fs.readdirSync(path.join(root, dir))
  .filter((f) => f.endsWith(suffix)).sort().map((f) => `${dir}/${f}`);
const plans = listed('fixtures/plans', '.plan.json');
const sessions = listed('fixtures/safety', '.session.json');

/** The vertices of a plan as numbers, in the plan's own order, and its edges between them. */
export function digraphOf(plan) {
  const at = new Map(plan.nodes.map((n, i) => [n.id, i]));
  const edges = plan.edges.map((e) => [at.get(e.from), at.get(e.to)]);
  return { vertices: plan.nodes.length, edges };
}

const ELAPSED = 1;
const MET = 2;
const UNKNOWN = 4;
const SOS = 8;
const DURESS = 16;
const AFTER = 32;

/** What taking one edge says about a route: the flags invariant S1 is stated in (ADR 0006). */
function flagOf(kind, on) {
  if (on === 'unknown') return UNKNOWN;
  if (kind === 'window') return { elapsed: ELAPSED, sos: SOS, duress: DURESS }[on] ?? 0;
  return kind === 'quorum' && on === 'met' ? MET : 0;
}

/** The effects a reply under duress may lead to, behind a friends' quorum after it (S1b, ADR 0019). */
const AFTER_DURESS = new Set(['simulated_release', 'simulated_notify']);

/** Whether a route with these flags may end in this effect: S1, S1a for a notice, S1b for duress. */
export function allowed(effect, flags) {
  const has = (f) => (flags & f) !== 0;
  if (has(UNKNOWN)) return false;
  if (effect.type === 'safety_notice') {
    return {
      sos: has(SOS) && !has(DURESS),
      contact_lost: has(ELAPSED) && !has(SOS) && !has(DURESS),
      duress: has(DURESS) && !has(SOS),
    }[effect.reason];
  }
  const since = has(DURESS) ? AFTER_DURESS.has(effect.type) && has(AFTER) : has(ELAPSED) && has(MET);
  return since && !has(SOS);
}

/** The steps some route from `start` leads to, over the edges `over` keeps. */
function reached(plan, start, over) {
  const seen = new Set([start]);
  for (const id of seen) plan.edges.filter((e) => e.from === id && over(e)).forEach((e) => seen.add(e.to));
  return seen;
}

/** The plan's routes as AlgoGlyph's packages ask for them: numbered steps, flagged edges. */
export function routesOf(plan) {
  const { vertices, edges } = digraphOf(plan);
  const kind = new Map(plan.nodes.map((n) => [n.id, n.spec.type]));
  const start = plan.nodes.findIndex((n) => n.spec.type === 'schedule');
  const all = plan.edges.map((e) => flagOf(kind.get(e.from), e.on));
  // A quorum no route reaches around a duress reply is met after one.
  const from = plan.nodes[start]?.id;
  const around = reached(plan, from, (e) => all[plan.edges.indexOf(e)] !== DURESS);
  const behind = reached(plan, from, () => true).difference(around);
  const flags = plan.edges.map((e, i) => all[i] | (all[i] === MET && behind.has(e.from) ? AFTER : 0));
  return {
    labelled: { vertices, source: start, edges: edges.map((e, i) => [...e, flags[i]]) },
    flow: { vertices, root: start, edges },
  };
}

/** The step a window waits for or a quorum counts, by the field that names it. */
const NAMED = { window: 'challenge', quorum: 'attestation' };

/** Whether a plan holds an effect: the one thing least time and its second opinion are asked of. */
const hasEffect = (plan) => plan.nodes.some((n) => n.spec.type === 'action');

/** The least-time answer of one soonest entry, in the form AlgoGlyph's Dijkstra answers. */
const found = (s) => ({
  status: 'found', cost: seconds(s.at_least), path: s.route.map((r) => r.node),
});

/** The capability a tool name stands for: algoglyph_graph_dijkstra is algoglyph.graph.dijkstra. */
export const capabilityOf = (tool) => tool.replace(/_/g, '.');

/** Why AlgoGlyph's server would not take a question; null when it serves the tool and accepts it. */
function unasked(q, capabilities) {
  const cap = capabilities.find((c) => c.id === capabilityOf(q.tool));
  if (!cap) return `AlgoGlyph serves no capability ${capabilityOf(q.tool)}`;
  // schemars writes number formats (double, uint32) that JSON Schema leaves to the caller; the
  // types and bounds are what is checked.
  const valid = new Ajv2020({ strict: false, allErrors: true, validateFormats: false })
    .compile(cap.input_schema);
  if (valid(q.arguments)) return null;
  const why = valid.errors.map((e) => `${e.instancePath || '/'} ${e.message}`).join('; ');
  return `${q.tool} refuses the arguments: ${why}`;
}

/** Every adapter of `probes` with what it is asked with. */
const over = (probes, how) => Object.fromEntries(Object.entries(probes)
  .map(([id, probe]) => [id, { ...how, ...probe }]));

/**
 * How each node's answer is read and which property judges it. A node without an adapter reads
 * not_run, with the reason, until one is written: the expected rows never shrink to what is easy.
 */
export const ADAPTERS = {
  // The validator's order of steps (Kahn's algorithm in gf-model) against the two-sided
  // certificate and an independent Kahn: a forward order of every step, no cycle reported.
  order: {
    fixtures: plans,
    asks: (plan) => (plan.nodes.length ? null : 'the plan has no step to order'),
    judge({ plan, report, oracle }) {
      const input = digraphOf(plan);
      const at = new Map(plan.nodes.map((n, i) => [n.id, i]));
      const order = report.inferred.order.map((id) => at.get(id));
      const place = [];
      order.forEach((v, i) => { place[v] = i; });
      const answer = { acyclic: true, order, cycle: [], place };
      const failures = ['forward-order-or-real-cycle', 'agrees-with-kahn']
        .flatMap((p) => judged(oracle, p, input, answer));
      return { checks: 2, failures };
    },
  },
  // The least time to each effect: every soonest entry is a path and cost the LP-dual
  // certificate accepts over the plan's waits, and every action left out of `soonest` is one the
  // schedule cannot reach at all.
  soonest: {
    fixtures: plans,
    asks: (plan) => (hasEffect(plan) ? null : 'the plan has no effect, so it has no least time'),
    judge({ plan, report, oracle }) {
      const { soonest, waits } = report.inferred;
      const start = plan.nodes.find((n) => n.spec.type === 'schedule').id;
      const failures = soonest.flatMap((s) => judged(oracle, CERTIFIED,
        { edges: waits, start: s.route[0].node, target: s.action }, found(s))
        .map((f) => `${s.action}: ${f}`));
      const named = new Set(soonest.map((s) => s.action));
      const left = plan.nodes.filter((n) => n.spec.type === 'action' && !named.has(n.id));
      for (const n of left) {
        const none = { status: 'no_path', cost: null, path: [] };
        failures.push(...judged(oracle, CERTIFIED, { edges: waits, start, target: n.id }, none)
          .map((f) => `${n.id} is not in soonest: ${f}`));
      }
      return { checks: soonest.length + left.length, failures };
    },
  },
  // Invariant S1: the oracle counts the routes to every step by the outcomes they take. Its count
  // of routes to effects and the steps no route reaches are the report's, and no route of a plan
  // the validator accepts ends in an effect it may not end in.
  outcomes: {
    fixtures: plans,
    asks: () => null,
    judge({ plan, report, oracle }) {
      const { labelled } = routesOf(plan);
      const refused = refusals(oracle, labelled);
      if (refused.length) return { checks: 1, failures: refused };
      const paths = oracle.exactPaths(labelled);
      const failures = [];
      let routes = 0n;
      plan.nodes.forEach((n, i) => {
        if (n.spec.type !== 'action') return;
        for (const [flags, count] of paths[i]) {
          routes += count;
          if (!allowed(n.spec.effect, flags)) {
            failures.push(`${n.id}: a route with the flags ${flags} may not end in this effect`);
          }
        }
      });
      const { action_paths: said, unreachable } = report.inferred;
      if (BigInt(said) !== routes) {
        failures.push(`action_paths is ${said}, the oracle counts ${routes}`);
      }
      const cut = plan.nodes.filter((n, i) => !paths[i].length).map((n) => n.id);
      if (`${unreachable}` !== `${cut}`) {
        failures.push(`unreachable is [${unreachable}], the oracle finds [${cut}]`);
      }
      return { checks: 3, failures };
    },
  },
  // The step a window or a quorum names must lie on every route to it. The oracle finds the
  // immediate dominators by taking each step out; the report warns exactly where one is missing.
  'all-pass': {
    fixtures: plans,
    asks: (plan) => (plan.nodes.some((n) => NAMED[n.spec.type]) ? null
      : 'no step of the plan names another it waits for'),
    judge({ plan, report, oracle }) {
      const { flow } = routesOf(plan);
      const refused = refusals(oracle, flow);
      if (refused.length) return { checks: 1, failures: refused };
      const { idom, depth } = oracle.documentedRun(flow);
      const at = new Map(plan.nodes.map((n, i) => [n.id, i]));
      const passes = (through, step) => {
        for (let x = step; x >= 0; x = idom[x]) if (x === through) return true;
        return false;
      };
      const failures = [];
      let checks = 0;
      plan.nodes.forEach((n, i) => {
        const field = NAMED[n.spec.type];
        if (!field) return;
        checks += 1;
        const around = depth[i] >= 0 && !passes(at.get(n.spec[field]), i);
        const warned = report.warnings.some((w) => w.code === 'reference_not_passed'
          && w.path === `nodes[${i}].spec.${field}`);
        if (around !== warned) {
          failures.push(`${n.id}: a route goes around '${n.spec[field]}' is ${around} for the `
            + `oracle and ${warned} for the report`);
        }
      });
      return { checks, failures };
    },
  },
  // The question validate_plan hands a client to ask AlgoGlyph's own server: a tool the pinned
  // revision serves, arguments its input schema accepts, and a question to which Grand Finale's
  // own answer is the one the certificate accepts.
  'second-opinion': {
    fixtures: plans,
    asks: (plan) => (hasEffect(plan) ? null : 'the plan has no effect to ask a second opinion of'),
    async judge({ plan, oracle, tools, capabilities }) {
      const { soonest } = await tools.call('validate_plan', { plan });
      const failures = [];
      for (const s of soonest) {
        const q = s.second_opinion;
        const why = unasked(q, capabilities);
        if (why) {
          failures.push(`${s.action}: ${why}`);
          continue;
        }
        const { input: { graph: { edges } }, params: { start, target } } = q.arguments;
        failures.push(...judged(oracle, CERTIFIED, { edges, start, target }, found(s))
          .map((f) => `${s.action}: ${f}`));
      }
      return { checks: soonest.length, failures };
    },
  },
  // Invariant S1 as a question for AlgoGlyph's server: it is the plan's routes as this file reads
  // them on its own, each effect may be reached by the flags S1 allows it, and every route the
  // oracle finds to an effect of an accepted plan has one of them.
  'routes-opinion': {
    fixtures: plans,
    asks: (plan) => (hasEffect(plan) ? null : 'the plan has no effect a route could lead to'),
    async judge({ plan, oracle, tools, capabilities }) {
      const { effects, second_opinion: q } = (await tools.call('validate_plan', { plan })).routes;
      if (!effects.length) return { checks: 0, failures: [] };
      const why = unasked(q, capabilities);
      const refused = why ? [why] : refusals(oracle, q.arguments);
      if (refused.length) return { checks: 1, failures: refused };
      const failures = [];
      const { labelled } = routesOf(plan);
      if (['vertices', 'source', 'edges'].some((k) => `${q.arguments[k]}` !== `${labelled[k]}`)) {
        failures.push("the question is not the plan's routes");
      }
      const said = effects.map((e) => `${e.vertex} ${e.action}: ${e.may_pass}`);
      const sorts = plan.nodes.some((n) => n.spec.duress) ? 64 : 16;
      const own = plan.nodes.flatMap((n, i) => (n.spec.type === 'action' ? [`${i} ${n.id}: ${
        Array.from({ length: sorts }, (_, f) => f).filter((f) => allowed(n.spec.effect, f))}`] : []));
      if (`${said}` !== `${own}`) failures.push(`the effects are [${said}], S1 says [${own}]`);
      const paths = oracle.exactPaths(q.arguments);
      for (const { action, vertex, may_pass: may } of effects) {
        for (const [flags] of paths[vertex]) {
          if (!may.includes(flags)) {
            failures.push(`${action}: a route with the flags ${flags} may not end in this effect`);
          }
        }
      }
      return { checks: 2 + effects.length, failures };
    },
  },
  // The uses whose answers stand in no report: the engine is asked questions made from the fixture
  // and its trace is read (algoglyph-probes.mjs, I0500).
  ...over(PLAN_PROBES, { fixtures: plans }),
  ...over(SESSION_PROBES, { fixtures: sessions, session: true }),
};

/** The fixtures a node is judged on: its adapter's, or the kind its source reads. */
function fixturesOf(node, root) {
  if (ADAPTERS[node.id]) return ADAPTERS[node.id].fixtures(root);
  return node.source?.includes('/safety/') ? sessions(root) : plans(root);
}

/**
 * One row's verdict from its adapter's result and from `nothing`: the reason the fixture asks the
 * node nothing, read from the fixture alone before the adapter runs (null when it asks). An
 * adapter that judged nothing is never taken for a fixture that asks nothing: either
 * contradiction is not_run, with what contradicts what.
 */
export function verdictOf({ checks, failures }, nothing) {
  const notRun = (why) => ({ verdict: 'not_run', checks: 0, failures: [why] });
  if (nothing) {
    if (checks || failures.length) {
      return notRun(`${nothing}, yet the adapter judged ${checks} question(s)`);
    }
    return { verdict: 'not_applicable', checks: 0, failures: [nothing] };
  }
  if (!checks) {
    return failures.length ? { verdict: 'not_run', checks: 0, failures }
      : notRun('the adapter judged nothing although the fixture asks');
  }
  return { verdict: failures.length ? 'disagrees' : 'agrees', checks, failures };
}

/** Rows for every (node, fixture), judged where an adapter and an oracle exist. */
export async function conformance({ root = ROOT, algoglyph, engine, registry }) {
  const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
  const revision = pinnedRevision(read('Cargo.toml'));
  const nodes = algorithmNodes(read('registry/architecture.toml'));
  if (!nodes.length) throw new Error('architecture.toml names no algorithm: nothing to judge');
  const oracles = new Map();
  for (const algorithm of new Set(nodes.map((n) => n.algorithm))) {
    const file = path.join(algoglyph, 'src/contract', `${algorithm}.mjs`);
    oracles.set(algorithm, fs.existsSync(file) ? await import(pathToFileURL(file).href) : null);
  }
  const capabilities = JSON.parse(fs.readFileSync(path.join(algoglyph, 'public/capabilities.json'),
    'utf8')).capabilities;
  const tools = toolbox({
    registry,
    surface: 'mcp',
    read: () => { throw new Error('reads nothing'); },
    engine: async () => engine,
  });
  const rows = [];
  for (const node of nodes) {
    const oracle = oracles.get(node.algorithm);
    const adapter = ADAPTERS[node.id];
    for (const fixture of fixturesOf(node, root)) {
      const row = { fixture, algorithm: node.algorithm, node: node.id };
      const notRun = (why) => rows.push({ ...row, verdict: 'not_run', checks: 0, failures: [why] });
      if (!oracle) {
        notRun(`AlgoGlyph ${revision.slice(0, 8)} has no oracle for ${node.algorithm}`);
      } else if (!adapter) {
        notRun(`no adapter reads node ${node.id}'s answer yet (scripts/algoglyph-conformance.mjs)`);
      } else {
        const asked = JSON.parse(read(fixture));
        const about = adapter.session ? { session: asked } : { plan: asked };
        const report = engine({ op: adapter.session ? 'safety_validate' : 'validate', ...about });
        if (!report.ok) {
          const codes = (report.errors ?? report.problems).map((e) => e.code).join(', ');
          notRun(`the validator refuses the fixture: ${codes}`);
          continue;
        }
        let result;
        try {
          result = await adapter.judge({
            ...about, report, oracle, oracles, tools, capabilities, engine, seconds,
          });
        } catch (e) {
          result = { checks: 0, failures: [`the adapter could not read the answer: ${e.message}`] };
        }
        rows.push({ ...row, ...verdictOf(result, adapter.asks(asked)) });
      }
    }
  }
  return { schema: SCHEMA, algoglyph: { repository: 'korczis/algoglyph', revision }, rows };
}

/** The revision an AlgoGlyph checkout stands at. */
export function checkoutRevision(dir) {
  return execFileSync('git', ['-C', dir, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
}

/** The command line: checks its inputs, writes the rows, says how many of each. */
export async function main(argv, { root = ROOT, log = console.log, warn = console.error } = {}) {
  const arg = (name, fallback) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : fallback);
  const algoglyph = arg('--algoglyph');
  const wasm = arg('--wasm', path.join(root, 'site/static/wasm/gf_wasm.wasm'));
  const site = arg('--site', path.join(root, 'site/public'));
  const out = arg('--out');
  if (!algoglyph) throw new Error('--algoglyph <checkout of korczis/algoglyph> is required');
  if (!fs.existsSync(wasm)) throw new Error(`no engine at ${wasm}: build the site first`);
  const tools = path.join(site, 'api/v1/en/tools.json');
  if (!fs.existsSync(tools)) throw new Error(`no tool registry at ${tools}: build the site first`);
  const pinned = pinnedRevision(fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8'));
  const at = checkoutRevision(algoglyph);
  if (at !== pinned) throw new Error(`the AlgoGlyph checkout is at ${at}, the pin is ${pinned}`);
  const engine = await engineFrom(fs.readFileSync(wasm));
  const registry = JSON.parse(fs.readFileSync(tools, 'utf8'));
  const result = await conformance({ root, algoglyph, engine, registry });
  const text = `${JSON.stringify(result, null, 2)}\n`;
  if (out) fs.writeFileSync(out, text);
  else log(text);
  const count = (v) => result.rows.filter((r) => r.verdict === v).length;
  warn(`algoglyph-conformance: ${result.rows.length} rows, ${count('agrees')} agree, `
    + `${count('disagrees')} disagree, ${count('not_run')} not run, `
    + `${count('not_applicable')} not applicable`);
  return result;
}

/* node:coverage ignore next 7 */
if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main(process.argv.slice(2)).catch((e) => {
    console.error(`algoglyph-conformance: ${e.message}`);
    process.exit(1);
  });
}
