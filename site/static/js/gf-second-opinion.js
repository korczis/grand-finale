// The second opinion on a plan, asked in the reader's own browser (I0501): AlgoGlyph's server
// (wasm/algoglyph_lab.wasm, built by scripts/algoglyph-lab.mjs) answers the questions validate_plan
// hands over, and each answer is compared with what the engine said. The engine marks the edges and
// says which marks an effect allows; AlgoGlyph's Rhai package counts the routes again, a second
// implementation beside the engine's kernel. The least time comes from that same kernel and from the
// engine's own graph, so its row shows only that the figure arrived whole. The opinion decides
// nothing: the engine's result stands either way.
const CONTRACT = 1;
const UNIT = { d: 86400, h: 3600, m: 60, s: 1 };
// The validator's reasons for refusing a route to an effect (path_refusal, crates/gf-model/src/validate.rs).
export const ROUTE_REFUSALS = ['unsafe_path', 'unsafe_notice_path', 'class_boundary'];

/** A span as a report writes it ("9d", "1h30m", "1d 2h", "0m") in seconds. */
export function seconds(span) {
  if (!/^(\d+[dhms] ?)*\d+[dhms]$/.test(String(span))) throw new Error(`"${span}" is not a span`);
  return [...String(span).matchAll(/(\d+)([dhms])/g)].reduce((sum, [, n, u]) => sum + Number(n) * UNIT[u], 0);
}

/** AlgoGlyph's MCP server as a function `(tool, arguments) -> structured answer`, from its bytes. */
export async function serverFrom(bytes) {
  const { instance: { exports: x } } = await WebAssembly.instantiate(bytes, {});
  if (x.ag_lab_contract() !== CONTRACT) throw new Error(`AlgoGlyph's server speaks contract ${x.ag_lab_contract()}, not ${CONTRACT}`);
  const post = (request) => {
    const input = new TextEncoder().encode(JSON.stringify(request));
    const at = x.ag_lab_input(input.length);
    // Past its limit the server gives no place to write to and refuses the length.
    if (at) new Uint8Array(x.memory.buffer, at, input.length).set(input);
    const length = x.ag_lab_run(input.length);
    return JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.ag_lab_output(), length)));
  };
  return (tool, args) => {
    const line = JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } });
    const envelope = post({ op: 'mcp', line });
    if (!envelope.ok) throw new Error(`${tool}: ${envelope.error.message}`);
    const { error, result } = JSON.parse(envelope.result.reply);
    if (error) throw new Error(`${tool}: ${error.message}`);
    if (result.isError) throw new Error(`${tool}: ${result.content[0].text}`);
    return result.structuredContent;
  };
}

/** What the server found of one effect: a loop (nothing is counted then), no route, or routes. */
function found({ acyclic, paths }, vertex, may) {
  if (!acyclic) return 'loop';
  if (!paths[vertex].length) return 'none';
  return paths[vertex].every(([flags]) => may.includes(flags)) ? 'allowed' : 'forbidden';
}

/**
 * Two rows per effect. `routes`: may every route end in it? `theirs` is what the server found, and a
 * loop never agrees, because the engine hands routes over only for a plan it holds to have none.
 * `soonest`: the least seconds from a due check-in; `agrees` is null when the engine gave no time
 * (a refused plan, an effect nothing leads to), for then nothing was compared.
 */
export function compare(report, ask) {
  const { effects, second_opinion: asked } = report.routes;
  const counted = ask(asked.tool, asked.arguments);
  return effects.flatMap(({ action, vertex, may_pass: may }) => {
    const ours = !report.errors.some((e) => e.path === `nodes.${action}` && ROUTE_REFUSALS.includes(e.code));
    const theirs = found(counted, vertex, may);
    const routes = { claim: 'routes', action, ours, theirs, agrees: theirs !== 'loop' && ours === (theirs !== 'forbidden') };
    const time = report.soonest.find((s) => s.action === action);
    if (!time) return [routes, { claim: 'soonest', action, agrees: null }];
    const { at_least: least, second_opinion: q } = time;
    const { cost } = ask(q.tool, q.arguments);
    return [routes, { claim: 'soonest', action, least, ours: seconds(least), theirs: cost, agrees: seconds(least) === cost }];
  });
}

/** Of all rows: any difference, everything compared and equal, or only a part compared. */
export function verdictOf(rows) {
  if (rows.some((r) => r.agrees === false)) return 'disagrees';
  return rows.every((r) => r.agrees) ? 'agrees' : 'partial';
}
