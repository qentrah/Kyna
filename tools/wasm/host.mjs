// Instantiate a Kyna module with explicit, synchronous host capabilities.
export function instantiateKyna(module, adapters = {}, clock = {}) {
  let api;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder("utf-8", { fatal: true });
  const read = (ptr, len) => decoder.decode(new Uint8Array(api.memory.buffer, ptr, len));
  const stack = [];
  const take = n => stack.splice(stack.length - n, n);
  function send(tag, n, x, ptr, len) {
    switch (tag) {
      case 0: stack.push(null); break;
      case 1: stack.push(Boolean(n)); break;
      case 2: stack.push(n); break;
      case 3: stack.push(x); break;
      case 4: stack.push(read(ptr, len)); break;
      case 5: stack.push(take(Number(n))); break;
      case 6: {
        const fields = take(2 * Number(n));
        const pairs = [];
        for (let i = 0; i < fields.length; i += 2) pairs.push([fields[i], fields[i + 1]]);
        stack.push(Object.fromEntries(pairs));
        break;
      }
      case 7: stack.push(BigInt.asUintN(64, n)); break;
      case 8: stack.push(new Uint8Array(api.memory.buffer, ptr, len).slice()); break;
      case 9: {
        let released = false;
        const callback = (...args) => {
          if (released) throw new Error("Released Kyna callback");
          respond(args, true);
          api.kyna_host_invoke(Number(n), args.length);
          return stack.pop();
        };
        callback.release = () => { released = true; api.kyna_host_release(Number(n)); };
        stack.push(callback);
        break;
      }
      case 10: stack.length = 0; break;
      default: throw new TypeError("Unknown Kyna value tag");
    }
  }
  // Validate the complete response before modifying the Wasm value stack.
  function respond(value, spread = false) {
    const events = [];
    function visit(v, depth) {
      if (depth > 128) throw new RangeError("Host result exceeds 128 levels");
      if (v == null) events.push([0]);
      else if (typeof v === "boolean") events.push([1, BigInt(v)]);
      else if (typeof v === "bigint") {
        if (v < -(1n << 63n) || v >= 1n << 64n) throw new RangeError("Integer outside Kyna range");
        events.push([v >= 1n << 63n ? 7 : 2, v]);
      } else if (typeof v === "number") events.push([3, 0n, v]);
      else if (typeof v === "string" || v instanceof Uint8Array) {
        const bytes = typeof v === "string" ? encoder.encode(v) : v.slice();
        events.push([typeof v === "string" ? 4 : 8, BigInt(bytes.length), 0, bytes]);
      } else if (Array.isArray(v)) {
        for (const item of v) visit(item, depth + 1);
        events.push([5, BigInt(v.length)]);
      } else if (typeof v === "object" && [Object.prototype, null].includes(Object.getPrototypeOf(v))) {
        const pairs = Object.entries(v);
        for (const [k, item] of pairs) { visit(k, depth + 1); visit(item, depth + 1); }
        events.push([6, BigInt(pairs.length)]);
      } else throw new TypeError("Expected a synchronous Kyna-compatible host result");
    }
    if (spread) for (const arg of value) visit(arg, 0);
    else visit(value, 0);
    for (const [tag, n = 0n, x = 0, bytes] of events) {
      if (bytes) {
        const ptr = api.kyna_host_reserve(bytes.length);
        new Uint8Array(api.memory.buffer, ptr, bytes.length).set(bytes);
      }
      api.kyna_host_push(tag, n, x);
    }
  }
  function call(ptr, len) {
    const name = read(ptr, len);
    const args = stack.splice(0);
    try {
      if (!Object.hasOwn(adapters, name)) throw new Error("Missing Kyna adapter " + name);
      respond(adapters[name](...args));
      return 0;
    } catch (error) {
      respond(String(error));
      return 1;
    }
  }
  api = new WebAssembly.Instance(module, { kyna: { ...clock, send, call } }).exports;
  return api;
}
