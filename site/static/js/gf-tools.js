// The public tools (rule project.public-data-has-an-api). They are capabilities (ADR 0025): each
// is declared once in its module under registry/capabilities/, and the generator compiles them into
// api/v1/<lang>/tools.json. The engine answers every one of them (`tool_answer`, ADR 0028), from the
// registry it was built with. This module carries a call to it, for WebMCP, for the console on the
// API page and for the MCP server in Node, each offering exactly what the registry exposes on it:
// it reads the published files the engine names, and holds the result to its output schema. It holds
// no address, key or network call of its own: the caller hands it `read(path)` for the site's public
// JSON and `engine()` for the engine.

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

// What a tool may read, whatever the engine names: the API and its description, the recorded runs,
// their explanations and the example bindings. This and ROUNDS are crates/gf-tools' own; a test
// compares them.
export const READABLE = /^(?:(?:api\/v1\/(?:cs|en)|sim|gen\/cases|gen\/bindings)\/[a-z0-9/.-]+|api\/v1\/openapi|gen\/words\.(?:cs|en))\.json$/;
// How many times files are read for one call.
export const ROUNDS = 2;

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

// How the engine ended a call: its result, the files it needs, or an error by its code. A request it
// cannot even read holds arguments nested too deep, which is the caller's; an engine that stopped is
// a defect.
function told(ask, request) {
  let said;
  try {
    said = ask({ op: 'tool_answer', ...request });
  } catch (e) {
    if (e instanceof WebAssembly.RuntimeError) throw e;
    throw new ToolError(e.message, 'input_invalid');
  }
  if (!said.error) return said;
  const { code, message } = said.error;
  throw code === 'defect' ? new ContractError(message) : new ToolError(message, code);
}

// The tools of one tools.json offered on one surface (`console`, `webmcp` or `mcp`), ready to call:
// exactly those whose exposure names it. A new capability changes no line here.
export function toolbox({ registry, read, engine, surface }) {
  if (!['console', 'webmcp', 'mcp'].includes(surface)) throw new Error(`gf-tools: no surface '${surface}'`);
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
    const ask = await loaded(engine);
    const files = {};
    let said;
    for (let round = 0; ; round++) {
      signal?.throwIfAborted();
      said = told(ask, { name, lang: registry.lang, args, files });
      if (!said.need) break;
      if (round === ROUNDS) throw new ContractError(`gf-tools: ${name} asks for files without end`);
      await Promise.all(said.need.map(async (path) => {
        if (!READABLE.test(path) || path.includes('..')) throw new ContractError(`gf-tools: ${name} may not read ${path}`);
        files[path] = await loaded(() => read(path));
      }));
    }
    const { result } = said;
    signal?.throwIfAborted();
    const broken = await outputProblem(tool, result);
    if (broken) throw new ContractError(broken);
    return result;
  };
  return { tools, call };
}
