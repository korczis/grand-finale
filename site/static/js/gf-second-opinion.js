// The second opinion on a plan, asked in the reader's own browser (I0501): AlgoGlyph's server
// (wasm/algoglyph_lab.wasm, built by scripts/algoglyph-lab.mjs) answers the questions validate_plan
// hands over, and each answer is compared with what the engine said. The routes are counted by
// AlgoGlyph's Rhai package, a second implementation beside the Rust kernel the engine calls; the
// least time comes from that same kernel, so its row proves the question, not the algorithm. The
// opinion decides nothing: the engine's result stands either way.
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

/**
 * Every question of the report put to the server: one row per effect and claim, with what the engine
 * said (`ours`), what the server found (`theirs`) and whether they agree. `routes`: may every route
 * end in this effect? `soonest`: the least seconds from a due check-in to it.
 */
export function compare(report, ask) {
  const rows = [];
  if (report.routes?.effects.length) {
    const { effects, second_opinion: q } = report.routes;
    const { paths } = ask(q.tool, q.arguments);
    for (const { action, vertex, may_pass: may } of effects) {
      const ours = !report.errors.some((e) => e.path === `nodes.${action}` && ROUTE_REFUSALS.includes(e.code));
      const theirs = paths[vertex].every(([flags]) => may.includes(flags));
      rows.push({ claim: 'routes', action, ours, theirs, agrees: ours === theirs });
    }
  }
  for (const { action, at_least: least, second_opinion: q } of report.soonest) {
    const ours = seconds(least);
    const { cost: theirs } = ask(q.tool, q.arguments);
    rows.push({ claim: 'soonest', action, least, ours, theirs, agrees: ours === theirs });
  }
  return rows;
}
