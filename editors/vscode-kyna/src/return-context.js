// Token offsets stay in UTF-16 units, matching VS Code document offsets.
const cache = new WeakMap();
const tokenPattern = /\s+|\/\*[\s\S]*?(?:\*\/|$)|(?:\/\/|#)[^\n]*|"(?:\\.|[^"\\])*"?|'(?:\\.|[^'\\])*'?|[A-Za-z_]\w*|\d+(?:\.\d+)?|[^\s]/g;
const identifier = /^[A-Za-z_]\w*$/;
const pairs = { '(': ')', '{': '}', '[': ']' };

function indexDocument(document) {
  const source = document.getText();
  const previous = cache.get(document);
  if (previous?.source === source) return previous;
  const tokens = [];
  const stack = [];
  for (const match of source.matchAll(tokenPattern)) {
    const value = match[0];
    if (/^(?:\s|#|\/\/|\/\*)/.test(value)) continue;
    const token = {value, offset:match.index};
    const i = tokens.length;
    if (Object.hasOwn(pairs, value)) stack.push(i);
    else if (stack.length && pairs[tokens[stack.at(-1)].value] === value) {
      token.pair = stack.pop();
      tokens[token.pair].pair = i;
    }
    tokens.push(token);
  }
  const text = (start, end) => start >= end ? '' :
    source.slice(tokens[start].offset, tokens[end-1].offset + tokens[end-1].value.length);
  const functions = [];
  const literals = new Map();
  const properties = new Map(), parameters = new Map(), returns = new Map();
  const typedNames = new Set();
  function parts(start, end, generic = false) {
    const ranges = [];
    let depth = 0;
    for (let i = start; i < end; i++) {
      const t = tokens[i];
      if (t.pair > i) i = t.pair;
      else if (generic && t.value === '<') depth++;
      else if (generic && t.value === '>') depth--;
      else if (!depth && t.value === ',') { ranges.push([start,i]); start = i+1; }
    }
    if (start < end) ranges.push([start,end]);
    return ranges;
  }
  for (let i = 0; i < tokens.length; i++) {
    const word = tokens[i].value;
    if (['intf','class','type'].includes(word) && identifier.test(tokens[i+1]?.value || ''))
      typedNames.add(tokens[i+1].value);
    if (word === 'import' && tokens[i+1]?.value === 'type' && tokens[i+2]?.value === '{') {
      for (const [,b] of parts(i+3, tokens[i+2].pair)) typedNames.add(tokens[b-1].value);
    }
    if (!['fn','func'].includes(word) || tokens[i+2]?.value !== '(') continue;
    const close = tokens[i+2].pair;
    if (close === undefined) continue;
    let body = close+1;
    if (tokens[body]?.value === ':') {
      while (body < tokens.length && !['{',';','}'].includes(tokens[body].value)) body++;
    }
    if (tokens[body]?.value !== '{') continue;
    const fn = {name:tokens[i+1].value, expected:text(close+2,body), params:new Map(), body, end:tokens[body].pair ?? tokens.length};
    for (const [a,b] of parts(i+3,close,true)) {
      if (tokens[a+1]?.value !== ':') continue;
      const binding = {name:tokens[a].value, type:text(a+2,b), offset:tokens[a].offset};
      fn.params.set(binding.name,binding);
      parameters.set(tokens[a].offset,binding);
    }
    functions.push(fn);
  }
  function infer(a,b,bindings) {
    if (a === b) return 'void';
    if (b !== a+1) return undefined;
    const value = tokens[a].value;
    if (value.startsWith('"')) return 'str';
    if (value.startsWith("'")) return 'char';
    if (/^\d/.test(value)) return value.includes('.') ? 'float' : 'int';
    if (['true','false'].includes(value)) return 'bool';
    if (value === 'null') return 'null';
    return bindings.get(value)?.type;
  }
  for (const fn of functions) {
    const scopes = [new Map(fn.params)];
    for (let i = fn.body+1; i < fn.end; i++) {
      const t = tokens[i], value = t.value;
      const bindings = scopes.at(-1);
      if (['var','let','const','set'].includes(value) && tokens[i+1]) {
        const name = tokens[i+1], separator = tokens[i+2]?.value;
        let end = i+3;
        while (end < fn.end && ![';', '=', '}'].includes(tokens[end].value)) {
          if (tokens[end].pair > end) end = tokens[end].pair;
          end++;
        }
        const type = separator === ':' ? text(i+3,end) : separator === '=' && infer(i+3,end,bindings);
        if (type) bindings.set(name.value,{name:name.value, type, offset:name.offset, kind:'local'});
        else bindings.delete(name.value);
      }
      if (value === '{') scopes.push(new Map(bindings));
      if (value === '}' && scopes.length > 1) scopes.pop();
      if (bindings.has(value) && tokens[i-1]?.value !== '.' && tokens[i+1]?.value !== ':')
        parameters.set(t.offset,bindings.get(value));
      if (value !== 'return') continue;
      let end = i+1;
      while (end < fn.end && ![';', '}'].includes(tokens[end].value)) {
        if (tokens[end].pair > end) end = tokens[end].pair;
        end++;
      }
      const a = i+1;
      let actual = infer(a,end,bindings);
      if (tokens[a]?.value === '{' && tokens[a].pair === end-1) {
        const shape = [];
        for (const [key,limit] of parts(a+1,end-1)) {
          if (tokens[key+1]?.value !== ':') { shape.push('…'); continue; }
          const raw = tokens[key].value;
          const name = raw.replace(/^"|"$/g,'');
          const type = infer(key+2,limit,bindings);
          shape.push(raw + ': ' + (type || '?'));
          properties.set(tokens[key].offset,{fn,name,type,expression:text(key+2,limit)});
        }
        actual = '{ ' + shape.join(', ') + ' }';
      }
      returns.set(t.offset,{fn,actual,expression:text(a,end)});
    }
  }
  // Untyped literals still expose their own keys and value expressions.
  for (let i = 0; i < tokens.length; i++) {
    const open = tokens[i];
    if (open.value !== '{' || open.pair === undefined || tokens[i+2]?.value !== ':') continue;
    // Interface and class bodies use declarations, not literal values.
    if (!['=', 'return', '(', ',', ':', '[', '=>'].includes(tokens[i-1]?.value)) continue;
    for (const [key,limit] of parts(i+1,open.pair)) {
      const token = tokens[key];
      if (tokens[key+1]?.value !== ':') continue;
      const binding = parameters.get(tokens[key+2]?.offset);
      const type = limit === key+3 && binding ? binding.type : infer(key+2,limit,new Map());
      if (limit === key+3 && type && !binding) {
        const literal = tokens[key+2];
        literals.set(literal.offset,{name:token.value,type,value:literal.value});
      }
      if (properties.has(token.offset)) continue;
      properties.set(token.offset,{name:token.value.replace(/^"|"$/g,''), type, expression:text(key+2,limit)});
    }
  }
  const primitiveTypes = new Set();
  for (const [i, token] of tokens.entries()) {
    if (/^(any|int|float|num|str|char|bool|void)$/.test(token.value) &&
        !['.', '?.'].includes(tokens[i-1]?.value) && !['(', ':'].includes(tokens[i+1]?.value))
      primitiveTypes.add(token.offset);
  }
  const result = {source,tokens,primitiveTypes,properties,parameters,returns,typedNames,literals};
  cache.set(document,result);
  return result;
}
module.exports = { indexDocument };
