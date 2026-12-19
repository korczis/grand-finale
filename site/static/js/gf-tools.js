// The public tools (rule project.public-data-has-an-api). registry/tools.toml declares them, the
// generator writes api/v1/<lang>/tools.json, and this one module runs them: for WebMCP, for the
// console on the API page and for the MCP server in Node. It holds no address, key or network call
// of its own: the caller hands it `read(path)` for the site's public JSON and `engine()` for the
// simulator, and each tool gets only the paths below and the engine operations its record declares.

// A refusal the caller can act on, as opposed to a defect.
export class ToolError extends Error {}

// A tool's code broke its own contract: its result does not fit the tool's output schema, or the
// registry's schema is not the one the checks were compiled from. A defect, never the caller's
// fault and never a result; MCP answers it as an internal error, the console and WebMCP show it.
export class ContractError extends Error {}

/** The request the engine gets: the operation that was checked against the tool's `engine`, never
 *  one a handler's request carries under the same key. */
export const engineRequest = (op, request) => ({ ...request, op });

// The output checks, compiled from registry/tools.toml by scripts/tool-outputs.mjs, loaded with the
// first call so that a page that offers the tools carries none of their weight.
let compiled = null;
const outputs = () => (compiled ??= import('./gen/tool-outputs.js'));

// Object keys sorted, so the registry's schema and the compiled one compare as data.
export const canonical = (v) => (Array.isArray(v) ? `[${v.map(canonical).join(',')}]`
  : v && typeof v === 'object' ? `{${Object.keys(v).sort().map((k) => `${JSON.stringify(k)}:${canonical(v[k])}`).join(',')}}`
    : JSON.stringify(v));

// Where a result leaves its contract, without the result's own values.
export async function outputProblem(tool, result) {
  const { SCHEMAS, [tool.name]: check } = await outputs();
  if (SCHEMAS[tool.name] !== canonical(tool.outputSchema)) return `the output schema of ${tool.name} is not the one its checks were compiled from`;
  if (check(result)) return null;
  const [e] = check.errors;
  return `${tool.name} returned a result outside its output schema: ${e.instancePath || '/'} ${e.message}`;
}

// What a tool may read: the API, the recorded runs and their explanations.
const READABLE = /^(?:api\/v1\/(?:cs|en)|sim|gen\/cases)\/[a-z0-9/.-]+\.json$/;

const TYPES = {
  object: (v) => v !== null && typeof v === 'object' && !Array.isArray(v),
  string: (v) => typeof v === 'string',
  integer: Number.isInteger,
};
const RULES = {
  type: (s, v) => [s].flat().some((t) => TYPES[t](v)) || `must be ${[s].flat().join(' or ')}`,
  enum: (s, v) => s.includes(v) || `must be one of: ${s.join(', ')}`,
  pattern: (s, v) => typeof v !== 'string' || new RegExp(s, 'u').test(v) || `must match ${s}`,
  minLength: (s, v) => typeof v !== 'string' || [...v].length >= s || `must have at least ${s} characters`,
  maxLength: (s, v) => typeof v !== 'string' || [...v].length <= s || `must have at most ${s} characters`,
  minimum: (s, v) => typeof v !== 'number' || v >= s || `must be at least ${s}`,
  maximum: (s, v) => typeof v !== 'number' || v <= s || `must be at most ${s}`,
};
const SILENT = new Set(['title', 'description']);

// What is wrong with a tool's arguments: the part of JSON Schema the registry can write. A keyword
// it does not know is an error, never a check left out.
export function problems(schema, args) {
  if (!TYPES.object(args)) return ['the arguments must be an object'];
  const out = [];
  for (const name of schema.required) if (!Object.hasOwn(args, name)) out.push(`${name} is required`);
  for (const [name, value] of Object.entries(args)) {
    if (!Object.hasOwn(schema.properties, name)) { out.push(`there is no parameter ${name}`); continue; }
    for (const [rule, wanted] of Object.entries(schema.properties[name])) {
      if (SILENT.has(rule)) continue;
      if (!RULES[rule]) throw new Error(`gf-tools: unknown schema keyword '${rule}'`);
      const verdict = RULES[rule](wanted, value);
      if (verdict !== true) { out.push(`${name} ${verdict}`); break; }
    }
  }
  return out;
}

// Letter case and accents do not matter when searching.
const plain = (s) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

async function playScenario(id, until, { read, ask }) {
  const run = await read(`sim/${id}.json`);
  const { trace } = await ask('simulate', { plan: run.plan, scenario: run.scenario, ...(until && { until }) });
  return { run, trace, same: trace.trace_digest === run.expect.trace_digest };
}

const item = async (kind, id, lang, read) => (await read(`api/v1/${lang}/${kind}/index.json`)).items.find((i) => i.id === id);

const HANDLERS = {
  async list_entities({ kind, lang }, { read }) {
    const { count, items } = await read(`api/v1/${lang}/${kind}/index.json`);
    return { kind, lang, count, items };
  },

  async get_entity({ kind, id, lang }, { read }) {
    if (!await item(kind, id, lang, read)) throw new ToolError(`there is no '${id}' among ${kind}; list_entities gives their ids`);
    return read(`api/v1/${lang}/${kind}/${id}.json`);
  },

  async search_site({ query, kind, limit = 20, lang }, { read }) {
    const words = plain(query).split(/\s+/).filter(Boolean);
    const { items } = await read(`api/v1/${lang}/index.json`);
    const inTitle = (i) => words.every((w) => plain(i.title).includes(w));
    const found = items.filter((i) => (!kind || i.kind === kind)
      && words.every((w) => plain(`${i.title} ${i.description} ${i.id}`).includes(w)));
    const ranked = [...found.filter(inTitle), ...found.filter((i) => !inTitle(i))];
    return { query, lang, count: found.length, items: ranked.slice(0, limit) };
  },

  async validate_plan({ plan }, { ask }) {
    const r = await ask('validate', { plan });
    const issues = (list) => list.map(({ code, path, message }) => ({ code, path, message }));
    const { soonest, waits } = r.inferred;
    // The same question in the form AlgoGlyph's own server reads: a client that has it connected
    // can ask there and compare. Nothing is called from here.
    const question = ({ action, route }) => ({
      tool: 'algoglyph_graph_dijkstra',
      arguments: { input: { kind: 'graph', graph: { edges: waits } }, params: { start: route[0].node, target: action } },
    });
    return {
      ok: r.ok,
      digest: r.digest,
      authorization: r.authorization.state,
      errors: issues(r.errors),
      warnings: issues(r.warnings),
      soonest: soonest.map((s) => ({ ...s, second_opinion: question(s) })),
    };
  },

  async simulate_scenario({ scenario, until, lang }, ctx) {
    const { trace, same } = await playScenario(scenario, until, ctx);
    return {
      scenario,
      plan: trace.plan,
      plan_digest: trace.plan_digest,
      trace_digest: trace.trace_digest,
      as_published: until ? null : same,
      now: trace.now,
      state: trace.status.state,
      reason: trace.status.reason,
      cycles: trace.cycles.map(({ cycle, result }) => ({ cycle, result })),
      simulated_effects: trace.intents.map(({ at, cycle, kind, reason }) => ({ at, cycle, kind, reason })),
      url: (await item('scenarios', scenario, lang, ctx.read)).url,
    };
  },

  async explain_run({ scenario, lang }, ctx) {
    const { trace, same } = await playScenario(scenario, '', ctx);
    if (!same) throw new ToolError(`the run of ${scenario} differs from the explained one (${trace.trace_digest}), so its explanation does not apply`);
    const [told, shown, rules] = await Promise.all([
      ctx.read(`gen/cases/${scenario}.${lang}.json`),
      item('scenarios', scenario, lang, ctx.read),
      ctx.read(`api/v1/${lang}/rules/index.json`),
    ]);
    const step = (s) => {
      const rule = s.rule && rules.items.find((r) => r.url.endsWith(`/${s.rule.path}`));
      return {
        n: s.n, at: s.at, offset: s.offset, what: s.label, where: s.node_name, then: s.then, who_can_step_in: s.intervene,
        engine_rule: s.engine_rule, ...(rule && { rule: { title: rule.title, url: rule.url } }),
      };
    };
    return { scenario, title: told.title, end: told.end_label, trace_digest: trace.trace_digest, decided: step(told.decided), steps: told.steps.map(step), url: shown.url };
  },
};

// The tools of one tools.json, ready to call. Every declared tool has its code and every piece of
// code is declared, or nothing is offered at all.
export function toolbox({ registry, read, engine }) {
  const declared = registry.tools.map((t) => t.name).sort().join(' ');
  const written = Object.keys(HANDLERS).sort().join(' ');
  if (declared !== written) throw new Error(`gf-tools: declared tools (${declared}) are not the written ones (${written})`);
  const call = async (name, args = {}, { signal } = {}) => {
    const tool = registry.tools.find((t) => t.name === name);
    if (!tool) throw new ToolError(`there is no tool '${name}'`);
    const wrong = problems(tool.inputSchema, args);
    if (wrong.length) throw new ToolError(wrong.join('; '));
    signal?.throwIfAborted();
    const result = await HANDLERS[name]({ lang: registry.lang, ...args }, {
      read: (path) => {
        if (!READABLE.test(path) || path.includes('..')) throw new Error(`gf-tools: ${name} may not read ${path}`);
        return read(path);
      },
      ask: async (op, request) => {
        if (!tool.engine.includes(op)) throw new Error(`gf-tools: ${name} may not ask the engine to ${op}`);
        return (await engine())(engineRequest(op, request));
      },
    });
    signal?.throwIfAborted();
    const broken = await outputProblem(tool, result);
    if (broken) throw new ContractError(broken);
    return result;
  };
  return { tools: registry.tools, call };
}
