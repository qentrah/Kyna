// Resolves exported declarations through named/namespace imports and re-exports.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');
const { moduleSearchPaths } = require('./module-search-paths');
const { maskSource } = require('./member-index');
const { namespaceMembers } = require('./language-catalog');
function bindings(list) {
  return list.split(',').map(value => value.trim().replace(/^type\s+/, ''))
    .map(value => value.match(/^([A-Za-z_]\w*)(?:\s+as\s+([A-Za-z_]\w*))?$/))
    .filter(Boolean).map(match => ({ original: match[1], local: match[2] || match[1] }));
}
function source(document) {
  return document.getText().replace(/^\s*#.*$/gm, line => ' '.repeat(line.length));
}

// Share include parsing across navigation, member completion and route discovery.
function* includedModules(text, masked = maskSource(text)) {
  const includes = /\binclude\s+(?:"([^"\n]+)"|([A-Za-z_]\w*))(?:\s+as\s+([A-Za-z_]\w*))?\s*;/g;
  for (const match of text.matchAll(includes)) {
    if (masked[match.index] !== 'i' || (match[2] && Object.hasOwn(namespaceMembers, match[2]))) continue;
    const specifier = match[1] || match[2];
    const alias = match[3] || path.basename(specifier).replace(/\.(?:kyna\.d|d\.ky|ky\.d|t\.ky|t\.kyna|kyna|ky)$/, '');
    yield { alias, specifier, start: match.index, end: match.index + match[0].length };
  }
}

function namespacePath(text, receiver) {
  for (const entry of includedModules(text)) if (entry.alias === receiver) return entry.specifier;
  for (const match of text.matchAll(/\bimport\s+(?:type\s+)?"([^"]+)"\s+as\s+([A-Za-z_]\w*)\s*;/g))
    if (match[2] === receiver) return match[1];
  for (const match of text.matchAll(/\bimport\s+(?:type\s+)?\*\s+as\s+([A-Za-z_]\w*)\s+from\s*"([^"]+)"\s*;/g))
    if (match[1] === receiver) return match[2];
}

// Use the literal's offsets so punctuation and suffixes are clickable too.
function moduleReference(document, position) {
  const text = document.getText();
  const masked = maskSource(text);
  const cursor = document.offsetAt(position);
  const range = document.getWordRangeAtPosition(position);
  const word = range && document.getText(range);
  const prefix = range && document.lineAt(position.line).text.slice(0, range.start.character);
  for (const { alias, specifier, start, end } of includedModules(text, masked)) {
    if ((cursor >= start && cursor < end) ||
        (alias === word && !/\.\s*$/.test(prefix) && masked[cursor] !== ' ')) return specifier;
  }
  const statements = /\b(?:import\s+(?:type\s+)?(?:(?:\{[^}]*\}|\*\s+as\s+\w+)\s+from\s+)?|export\s+(?:type\s+)?(?:\*|\{[^}]*\})\s+from\s+)"([^"\n]+)"(?:\s+as\s+(\w+))?/g;
  for (const match of text.matchAll(statements)) {
    if (masked[match.index] !== match[0][0]) continue;
    const start = match.index + match[0].indexOf('"');
    const alias = match[2] || match[0].match(/\*\s+as\s+(\w+)\s+from/)?.[1];
    if ((match[0].startsWith('import') && cursor >= match.index && cursor < match.index + 6) ||
        (cursor >= start && cursor <= start + match[1].length + 1) ||
        (alias && alias === word && !/\.\s*$/.test(prefix) &&
          masked.slice(document.offsetAt(range.start), document.offsetAt(range.end)) === word))
      return match[1];
  }
}
async function openModule(document, specifier) {
  const roots = [path.dirname(document.fileName), ...await moduleSearchPaths(document)];
  for (const root of roots) {
    const base = path.resolve(root, specifier);
    const candidates = path.extname(specifier) ? [base] :
      [base, ...['.kyna.d', '.kyna', '.d.ky', '.ky.d', '.ky', '.t.kyna', '.t.ky'].map(suffix => base + suffix)];
    for (const file of candidates) {
      try { return await vscode.workspace.openTextDocument(vscode.Uri.file(file)); } catch (_) {}
      try {
        if (!fs.statSync(file).isDirectory()) continue;
        const documents = [];
        const files = fs.readdirSync(file).filter(name => /\.(?:ky|kyna|kyna\.d|ky\.d|d\.ky)$/.test(name)).sort();
        if (files.length > 64) return undefined;
        for (const name of files) documents.push(await vscode.workspace.openTextDocument(vscode.Uri.file(path.join(file,name))));
        if (documents.length) return {fileName:file, packageDocuments:documents, getText:()=>documents.map(item=>item.getText()).join('\n')};
      } catch (_) {}
    }
  }
  return undefined;
}
async function resolveExport(document, name, seen) {
  if (document.packageDocuments) {
    for (const member of document.packageDocuments) {
      const found = await resolveExport(member,name,seen);
      if (found) return found;
    }
    return undefined;
  }
  const key = `${document.fileName}\0${name}`;
  if (seen.has(key) || seen.size >= 64) return undefined;
  seen.add(key);
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  if (new RegExp(`\\bexport\\s+(?:public\\s+)?(?:class|intf|type|fn|func|var|const|let|set)\\s+${escaped}\\b`).test(source(document)))
    return { document, name };
  for (const match of source(document).matchAll(/\bexport\s+(?:type\s+)?\{([^}]+)\}\s*(?:from\s*"([^"]+)")?\s*;/g)) {
    const binding = bindings(match[1]).find(item => item.local === name);
    if (!binding) continue;
    if (match[2]) {
      const target = await openModule(document, match[2]);
      return target ? resolveExport(target, binding.original, seen) : undefined;
    }
    const imported = await resolveImportedDeclaration(document, binding.original, undefined, seen);
    if (imported) return imported;
    const local = new RegExp(`\\b(?:class|intf|type|fn|func|var|const|let|set)\\s+${binding.original}\\b`);
    if (local.test(source(document))) return { document, name: binding.original };
  }
  // Star re-exports expose the original exported name.
  for (const match of source(document).matchAll(/\bexport\s+(?:type\s+)?\*\s+from\s*"([^"]+)"\s*;/g)) {
    const target = await openModule(document, match[1]);
    const declaration = target && await resolveExport(target, name, seen);
    if (declaration) return declaration;
  }
  return undefined;
}
async function resolveImportedDeclaration(document, name, receiver, seen = new Set()) {
  const text = source(document);
  for (const match of text.matchAll(/\bimport\s+(?:type\s+)?\{([^}]+)\}\s+from\s*"([^"]+)"\s*;/g)) {
    if (receiver) continue;
    const binding = bindings(match[1]).find(item => item.local === name);
    if (!binding) continue;
    const target = await openModule(document, match[2]);
    return target ? resolveExport(target, binding.original, seen) : undefined;
  }
  if (!receiver) return undefined;
  const specifier = namespacePath(text, receiver);
  if (!specifier) return undefined;
  const target = await openModule(document, specifier);
  return target ? resolveExport(target, name, seen) : undefined;
}
async function exportedSymbols(document, seen = new Set()) {
  if (document.packageDocuments) {
    const entries = new Map();
    for (const member of document.packageDocuments)
      for (const entry of await exportedSymbols(member,seen)) entries.set(entry.name,entry);
    return [...entries.values()];
  }
  if (seen.has(document.fileName) || seen.size >= 64) return [];
  seen.add(document.fileName);
  const entries = new Map();
  for (const match of source(document).matchAll(/\bexport\s+(?:public\s+)?(class|intf|type|fn|func|var|const|let|set)\s+([A-Za-z_]\w*)/g))
    entries.set(match[2], { name: match[2], kind: match[1] });
  for (const match of source(document).matchAll(/\bexport\s+(type\s+)?\{([^}]+)\}\s*(?:from\s*"([^"]+)")?\s*;/g))
    for (const binding of bindings(match[2])) entries.set(binding.local, { name: binding.local, kind: match[1] ? 'type' : 'export' });
  for (const match of source(document).matchAll(/\bexport\s+(?:type\s+)?\*\s+from\s*"([^"]+)"\s*;/g)) {
    const target = await openModule(document, match[1]);
    if (target) for (const entry of await exportedSymbols(target, seen))
      if (!entries.has(entry.name)) entries.set(entry.name, entry);
  }
  return [...entries.values()];
}
module.exports = { includedModules, namespacePath, moduleReference, resolveImportedDeclaration, openModule, exportedSymbols };
