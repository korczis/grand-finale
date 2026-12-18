// The Rust engine as a function, from the bytes of gf_wasm.wasm (crates/gf-wasm, raw C ABI:
// gf_alloc, gf_free, gf_call returning (ptr << 32) | len). The one copy of this glue: the
// simulation pages, the tool console, WebMCP and the MCP server (Node) all import it.
export async function engineFrom(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const x = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return (request) => {
    const input = enc.encode(JSON.stringify(request));
    const ptr = x.gf_alloc(input.length);
    new Uint8Array(x.memory.buffer, ptr, input.length).set(input);
    const packed = BigInt.asUintN(64, BigInt(x.gf_call(ptr, input.length)));
    x.gf_free(ptr, input.length);
    const outPtr = Number(packed >> 32n);
    const outLen = Number(packed & 0xffffffffn);
    const text = dec.decode(new Uint8Array(x.memory.buffer, outPtr, outLen).slice());
    x.gf_free(outPtr, outLen);
    const reply = JSON.parse(text);
    if (!reply.ok) throw new Error(reply.error);
    return reply.result;
  };
}
