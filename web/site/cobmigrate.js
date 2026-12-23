/** Loads the WebAssembly build. Returns a function from request to reply (web/wasm/src/lib.rs). */
export async function load(url) {
  const bytes = typeof url === "string" ? await (await fetch(url)).arrayBuffer() : url;
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const x = instance.exports;
  return (request) => {
    const b = new TextEncoder().encode(JSON.stringify(request));
    const p = x.cm_alloc(b.length);
    new Uint8Array(x.memory.buffer, p, b.length).set(b);
    x.cm_run(p, b.length);
    return JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.cm_out_ptr(), x.cm_out_len())));
  };
}
