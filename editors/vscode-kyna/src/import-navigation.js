// Resolves exported declarations through named/namespace imports and re-exports.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');
const { moduleSearchPaths } = require('./module-search-paths');
function bindings(list) {
  return list.split(',').map(value => value.trim().replace(/^type\s+/, ''))
    .map(value => value.match(/^([A-Za-z_]\w*)(?:\s+as\s+([A-Za-z_]\w*))?$/))
    .filter(Boolean).map(match => ({ original: match[1], local: match[2] || match[1] }));
}
function source(document) {
  return document.getText().replace(/^\s*#.*$/gm, line => ' '.repeat(line.length));
}
async function openModule(document, specifier) {
  const roots = [path.dirname(document.fileName), ...await moduleSearchPaths(document)];
  for (const root of roots) {
    const base = path.resolve(root, specifier);
    const candidates = path.extname(specifier) ? [base] :
      [base, ...['.kyna.d', '.kyna', '.d.ky', '.ky.d', '.ky', '.t.ky'].map(suffix => base + suffix)];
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
  if (!receiver) {
    for (const binding of text.matchAll(/\bimport\s+([A-Za-z_]\w*)\s+from\s*"([^"]+)"\s*;/g)) {
      if (binding[1] !== name) continue;
      const target = await openModule(document, binding[2]);
      if (!target) return undefined;
      for (const member of target.packageDocuments || [target]) {
        const declaration = source(member).match(/^\s*export\s+default\s+(?:fn|func|class|var|let|const|set)\s+([A-Za-z_]\w*)/m);
        if (declaration) return { document: member, name: declaration[1] };
      }
    }
    return undefined;
  }
  const patterns = [/\bimport\s+(?:type\s+)?"([^"]+)"\s+as\s+([A-Za-z_]\w*)\s*;/g,
    /\bimport\s+(?:type\s+)?\*\s+as\s+([A-Za-z_]\w*)\s+from\s*"([^"]+)"\s*;/g];
  for (let index = 0; index < patterns.length; index++) {
    for (const match of text.matchAll(patterns[index])) {
      const alias = match[index === 0 ? 2 : 1], specifier = match[index === 0 ? 1 : 2];
      if (alias !== receiver) continue;
      const target = await openModule(document, specifier);
      return target ? resolveExport(target, name, seen) : undefined;
    }
  }
  return undefined;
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
module.exports = { resolveImportedDeclaration, openModule, exportedSymbols };
