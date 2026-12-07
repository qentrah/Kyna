// Build an offset index once per document version. Strings and comments are
// single tokens so their punctuation cannot close an enclosing call.
const types = {
  string: 'Alias for str. A string contains text.',
  object: 'A collection of named fields.',
  array: 'An ordered collection. Use array<T> to specify the element type.',
  str: 'String of text (also spelled string), for example "hello".',
  char: "One character, for example 'a'.",
  int: 'Integer (whole number), for example 42.',
  float: 'Floating-point number, for example 3.14.',
  num: 'Numeric type accepting both int and float.',
  bool: 'Boolean value: true or false.',
  null: 'The absence of a value. T? permits either T or null.',
  void: 'A function return type with no result value.',
  any: 'A value whose type is checked dynamically.'
};
const fetchOptions = 'method: str, headers: object, body: str, timeout: int (milliseconds)';
const calls = {
  'http.server': ['(options?) → object', 'host: str (default "127.0.0.1"), port: int (default 3000). Project [server] settings take precedence.'],
  'http.response': ['(body: any, options?) → object', 'status: int, headers: object'],
  'http.json': ['(value: any, status?: int) → object', 'Returns a JSON response.'],
  'http.redirect': ['(location: str, status?: int) → object', 'Returns a redirect response.'],
  'http.fetch': ['(url: str, options?) → object', fetchOptions],
  'http.tryFetch': ['(url: str, options?) → object', fetchOptions],
  'http.request': ['(url: str, options?) → object', fetchOptions],
  'json.stringify': ['(value: any) → str', 'Returns JSON text.'],
  'json.decode': ['(text: str, shape: object) → object', 'Validates JSON against a schema. A str field accepts inclusive minLength and maxLength bounds in Unicode code points. Check ok before reading value or error.'],
  'json.parse': ['(text: str) → any', 'Parses JSON text.']
};
const cache = new WeakMap();
function buildIndex(text) {
  const entries = new Map();
  const stack = [];
  let previous = '', qualified = '';
  const tokens = /#[^\n]*|\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d+(?:\.\d+)?\b|[A-Za-z_]\w*|[^\s]/g;
  for (const match of text.matchAll(tokens)) {
    const token = match[0];
    if (/^(?:#|\/\/|\/\*)/.test(token)) continue;
    const parent = stack.at(-1);
    let call;
    if ('([{'.includes(token)) {
      call = token === '(' ? (Object.hasOwn(calls, qualified) ? qualified : undefined) : parent?.call;
      stack.push({call});
    } else if (')]}'.includes(token)) {
      call = stack.pop()?.call;
    } else if (/^\w+$/.test(token) && parent?.call && /^\s*:/.test(text.slice(match.index + token.length, match.index + token.length + 16))) {
      call = parent.call;
    }
    qualified = previous === '.' ? qualified + '.' + token : token === '.' ? qualified : token;
    if (Object.hasOwn(calls, qualified)) call = qualified;
    const type = token[0] === "'" ? 'char' : token[0] === '"' ? 'str' :
      /^\d/.test(token) ? (token.includes('.') ? 'float' : 'int') :
      /^(true|false)$/.test(token) ? 'bool' : Object.hasOwn(types, token) ? token : undefined;
    if (call || type) entries.set(match.index, {end: match.index + token.length, call, type});
    previous = token;
  }
  return [...entries];
}
function contextAt(document, position) {
  let snapshot = cache.get(document);
  if (!snapshot || snapshot.version !== document.version) {
    snapshot = {version: document.version, entries: buildIndex(document.getText())};
    cache.set(document, snapshot);
  }
  const offset = document.offsetAt ? document.offsetAt(position) :
    document.getText().split('\n').slice(0, position.line).reduce((sum,line) => sum + line.length + 1, position.character);
  let low = 0, high = snapshot.entries.length;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (snapshot.entries[mid][0] <= offset) low = mid + 1;
    else high = mid;
  }
  const item = snapshot.entries[low-1]?.[1];
  if (!item || offset >= item.end) return;
  if (item.call) {
    const [signature, help] = calls[item.call];
    return '*Built-in function*\n\n`' + item.call + signature + '`\n\n' + help;
  }
  return '*Built-in type*\n\n`' + item.type + '` — ' + types[item.type];
}
module.exports = { contextAt, types };
