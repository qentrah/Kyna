// Keep offsets intact while excluding comments and literals from structural matching.
function maskSource(source) {
  return source.replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\/\*[\s\S]*?(?:\*\/|$)|(?:#|\/\/)[^\n]*/g,
    token => token.replace(/[^\n]/g, ' '));
}

function bindingType(masked, receiver) {
  let type;
  const pattern = /\b([A-Za-z_]\w*)\s*:\s*([A-Za-z_]\w*)|\b(?:var|const|let|set)\s+(\w+)\s*=\s*new\s+(\w+)/g;
    for (const m of masked.matchAll(pattern))
      if ((m[1] || m[3]) === receiver) type = m[2] || m[4];
  return type;
}

function memberIndex(source, receiver, offset, namedType) {
  const masked = maskSource(source);
  const types = new Map();
  let enclosing;
  for (const match of masked.matchAll(/\b(?:class|intf)\s+(\w+)(?:\s*<[^>{}]*>)?(?:\s+extends\s+(\w+))?[^;{}]*\{/g)) {
    const [, name, parent] = match;
    const start = match.index + match[0].length;
    let depth = 1;
    let end = start;
    let surface = '';
    for (; end < masked.length && depth; end++) {
      const c = masked[end];
      if (c === '}') depth--;
      surface += depth === 1 || c === '\n' ? c : ' ';
      if (c === '{') depth++;
    }
    const members = new Map();
    const pattern = /(?:^|[;{}\n])[ \t]*(?:(?:public|private|protected|static|override|final|abstract)\s+)*(?:fn\s+|func\s+)?([A-Za-z_]\w*)[ \t]*(\([^()]*\)(?:[ \t]*:[ \t]*[^;{\n]+)?|:[ \t]*[^;={}\n]+)/g;
    for (const field of surface.matchAll(pattern)) {
      const signature = field[1] + field[2].trimEnd();
      const prefix = field[0].slice(0, -field[2].length).trimEnd();
      const memberOffset = start + field.index + prefix.length - field[1].length;
      const line = source.slice(0, memberOffset).split('\n').length;
      members.set(field[1], { owner: name, signature, offset: memberOffset, line,
        label: field[2].startsWith('(') ? 'method' : 'field' });
    }
    types.set(name, { members, parent });
    if (offset >= start && offset < end) enclosing = name;
  }
  let type;
  if (namedType) type = namedType;
  else if (receiver === 'self') type = enclosing;
  else if (receiver === 'super') type = types.get(enclosing)?.parent;
  else {
    type = bindingType(masked.slice(0, offset), receiver);
  }
  if (!types.has(type)) return undefined;
  const members = new Map(), visited = new Set();
  while (types.has(type) && !visited.has(type)) {
    visited.add(type);
    const entry = types.get(type);
    for (const [name, member] of entry.members) if (!members.has(name)) members.set(name, member);
    type = entry.parent;
  }
  return members;
}

module.exports = { memberIndex, maskSource, bindingType };
