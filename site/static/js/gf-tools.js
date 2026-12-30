// The public tools (rule project.public-data-has-an-api). They are capabilities (ADR 0025): each
// is declared once in its module under registry/capabilities/, the generator compiles them into
// api/v1/<lang>/tools.json. Its answer is the engine operation it names (`answer`, ADR 0028), or its
// handler's: the export of the same name in capabilities/<module>.js, composed by
// gen/capabilities.js. This one module runs them: for WebMCP,
// for the console on the API page and for the MCP server in Node, each offering exactly what the
// registry exposes on it. It holds no address, key or network call of its own: the caller hands it
// `read(path)` for the site's public JSON and `engine()` for the simulator, and each tool gets only
// the paths below and the engine operations its record declares.
import { MODULES } from './gen/capabilities.js';

// How a call ends without an answer: one code of the registry's list (registry/capabilities.toml),
// the same on every surface. This is a refusal the caller can act on, as opposed to a defect.
export class ToolError extends Error {
  constructor(message, code = 'refused') { super(message); this.code = code; }
}

// A file of the site or the engine could not be read.
export class DataError extends Error {
  constructor(cause) { super(cause.message, { cause }); this.code = 'data_unavailable'; }
}

// A tool's code broke its own contract: its result does not fit the tool's output schema, or the
// registry's schema is not the one the checks were compiled from. A defect, never the caller's
// fault and never a result; MCP answers it as an internal error, the console and WebMCP show it.
export class ContractError extends Error {
  constructor(message) { super(message); this.code = 'defect'; }
}

/** The registry's code of a failed call: an error that is none of the above is a defect. */
export const codeOf = (e) => ([ToolError, DataError, ContractError].some((c) => e instanceof c) ? e.code : 'defect');

// The engine operations any tool may ask for, whatever a served tools.json says: the engine's table
// offers tools these and no other (crates/gf-wasm OPERATIONS), and the API gate pins the same set,
// so a widening is a change a reviewer sees in all three places (ADR 0025).
export const TOOL_OPERATIONS = Object.freeze(['plan_report', 'simulate', 'connectors', 'connector', 'binding_check']);

/** The request the engine gets: the operation that was checked against the tool's `engine`, never
 *  one a handler's request carries under the same key. */
export const engineRequest = (op, request) => ({ ...request, op });

// The output checks, compiled from the capability registry by scripts/tool-outputs.mjs, loaded with
// the first call so that a page that offers the tools carries none of their weight.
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

// What a tool may read: the API and its description, the recorded runs, their explanations and the
// example bindings.
const READABLE = /^(?:(?:api\/v1\/(?:cs|en)|sim|gen\/cases|gen\/bindings)\/[a-z0-9/.-]+|api\/v1\/openapi)\.json$/;

// The arguments as the JSON every surface carries: what is judged is what the tool gets. A text cut
// inside a character has no JSON form every reader takes, so it is refused by name.
function carried(args) {
  const whole = (v) => typeof v !== 'string' || v.isWellFormed();
  const text = JSON.stringify(args, (k, v) => {
    if (whole(k) && whole(v)) return v;
    throw new ToolError('the arguments hold a text that is not whole Unicode characters', 'input_invalid');
  });
  return JSON.parse(text ?? 'null');
}

/** What is wrong with a tool's arguments. The engine judges them (crates/gf-wasm/src/tool.rs), the
 *  one check the command line runs too. A request it cannot even read is the caller's; a schema it
 *  cannot judge, or an engine that stopped, is a defect. */
export function problems(ask, schema, args) {
  let judged;
  try {
    judged = ask({ op: 'tool_input', schema, args });
  } catch (e) {
    if (e instanceof WebAssembly.RuntimeError) throw e;
    return [e.message];
  }
  if (judged.defect) throw new ContractError(`gf-tools: ${judged.defect}`);
  return judged.problems;
}

// Every handler by its capability's name: the exports of the composed modules. A name two modules
// export is refused, never decided by their order.
export function handlersOf(modules) {
  const out = {};
  for (const [module, handlers] of Object.entries(modules)) {
    for (const [name, handler] of Object.entries(handlers)) {
      if (Object.hasOwn(out, name)) throw new Error(`gf-tools: two modules export ${name} (the second is ${module})`);
      out[name] = handler;
    }
  }
  return out;
}

// The tools of one tools.json offered on one surface (`console`, `webmcp` or `mcp`), ready to call:
// exactly those whose exposure names it. Every declared tool has its code, or the engine operation
// that answers it, and every piece of code is declared, or nothing is offered at all. `modules` is the
// composition, given by the tests; a new capability changes no line here.
export function toolbox({ registry, read, engine, surface, modules = MODULES }) {
  if (!['console', 'webmcp', 'mcp'].includes(surface)) throw new Error(`gf-tools: no surface '${surface}'`);
  const HANDLERS = handlersOf(modules);
  const declared = registry.tools.filter((t) => !t.answer).map((t) => t.name).sort().join(' ');
  const written = Object.keys(HANDLERS).sort().join(' ');
  if (declared !== written) throw new Error(`gf-tools: declared tools (${declared}) are not the written ones (${written})`);
  const tools = registry.tools.filter((t) => t.exposure.includes(surface));
  const loaded = async (get) => {
    try {
      return await get();
    } catch (e) {
      throw new DataError(e);
    }
  };
  const call = async (name, given = {}, { signal } = {}) => {
    const tool = tools.find((t) => t.name === name);
    if (!tool && registry.tools.some((t) => t.name === name)) throw new ToolError(`the tool '${name}' is not offered on ${surface}`, 'not_offered');
    if (!tool) throw new ToolError(`there is no tool '${name}'`, 'unknown_tool');
    const args = carried(given);
    const wrong = problems(await loaded(engine), tool.inputSchema, args);
    if (wrong.length) throw new ToolError(wrong.join('; '), 'input_invalid');
    signal?.throwIfAborted();
    const ask = async (op, request) => {
      if (!TOOL_OPERATIONS.includes(op) || !tool.engine.includes(op)) throw new Error(`gf-tools: ${name} may not ask the engine to ${op}`);
      return (await loaded(engine))(engineRequest(op, request));
    };
    const result = tool.answer ? await ask(tool.answer, args) : await HANDLERS[name]({ lang: registry.lang, ...args }, {
      read: (path) => {
        if (!READABLE.test(path) || path.includes('..')) throw new Error(`gf-tools: ${name} may not read ${path}`);
        return loaded(() => read(path));
      },
      ask,
      refuse: (message) => { throw new ToolError(message); },
    });
    signal?.throwIfAborted();
    const broken = await outputProblem(tool, result);
    if (broken) throw new ContractError(broken);
    return result;
  };
  return { tools, call };
}
