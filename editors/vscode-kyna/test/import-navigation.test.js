// Verify imported types, aliases, re-exports, visibility, and unsaved modules.
const test = require('node:test');
const assert = require('node:assert/strict');
const Module = require('node:module');
const path = require('node:path');
const documents = new Map();
function document(file, text) {
  const doc = { fileName: path.resolve('/project', file), getText: range => range ? text.split('\n')[range.start.line].slice(range.start.character, range.end.character) : text,
    offsetAt: ({line, character}) => text.split('\n').slice(0, line).reduce((n, s) => n + s.length + 1, character),
    lineAt: line => ({ text: doc.getText().split('\n')[line] }),
    get lineCount() { return doc.getText().split('\n').length; },
    getWordRangeAtPosition: position => {
      const line = doc.lineAt(position.line).text;
      for (const match of line.matchAll(/[A-Za-z_]\w*/g))
        if (position.character >= match.index && position.character <= match.index + match[0].length)
          return { start: { line: position.line, character: match.index }, end: { line: position.line, character: match.index + match[0].length } };
    }
  };
  doc.uri = { fsPath: doc.fileName };
  documents.set(doc.fileName, doc); return doc;
}
class Position { constructor(line, character) { Object.assign(this, { line, character }); } }
class Location { constructor(uri, position) { Object.assign(this, { uri, position }); } }
class MarkdownString { constructor(value = '') { this.value = value; } appendCodeblock(value) { this.value += value; } appendText(value) { this.value += value; } appendMarkdown(value) { this.value += value; } }
class Hover { constructor(contents, range) { Object.assign(this, { contents, range }); } }
const vscode = { Position, Location, MarkdownString, Hover, CompletionItemKind: {}, Uri: { file: fsPath => ({ fsPath }) }, workspace: {
  openTextDocument: async uri => {
    if (!documents.has(uri.fsPath)) throw new Error('missing module');
    return documents.get(uri.fsPath);
  }
} };
const load = Module._load;
Module._load = function(name, ...args) { return name === 'vscode' ? vscode : load.call(this, name, ...args); };
const { resolveImportedDeclaration, exportedSymbols } = require('../src/import-navigation');
const { hoverProvider, definitionProvider } = require('../src/language-features');
Module._load = load;
test('named type aliases navigate to the unsaved exported declaration', async () => {
  const target = document('t.ky', 'export intf Shape { width: int; }\ntype Hidden = int;');
  const main = document('main.ky', 'import type { Shape as Local } from "./t";\nvar value: Local;');
  assert.deepEqual(await resolveImportedDeclaration(main, 'Local'), { document: target, name: 'Shape' });
  target.getText = () => 'export type Shape = int;';
  assert.deepEqual(await resolveImportedDeclaration(main, 'Local'), { document: target, name: 'Shape' });
  const privateImport = document('private.ky', 'import type { Hidden } from "./t.ky";');
  assert.equal(await resolveImportedDeclaration(privateImport, 'Hidden'), undefined);
});
test('namespace types resolve aliases and chained re-exports', async () => {
  const target = document('types.kyna', 'export type Original = int;');
  document('barrel.ky', 'export type { Original as Public } from "./types.kyna";');
  const main = document('namespace.ky', 'import type * as Types from "./barrel.ky";');
  assert.deepEqual(await resolveImportedDeclaration(main, 'Public', 'Types'), { document: target, name: 'Original' });
  const legacy = document('legacy.ky', 'import "./types.kyna" as Types;');
  assert.deepEqual(await resolveImportedDeclaration(legacy, 'Original', 'Types'), { document: target, name: 'Original' });
});
test('star re-exports terminate cycles and missing modules safely', async () => {
  document('cycle-a.ky', 'export type * from "./cycle-b.ky";');
  document('cycle-b.ky', 'export type * from "./cycle-a.ky";');
  const main = document('cycle.ky', 'import type { Missing } from "./cycle-a.ky";');
  assert.equal(await resolveImportedDeclaration(main, 'Missing'), undefined);
  const missing = document('missing.ky', 'import type { Missing } from "./absent.ky";');
  assert.equal(await resolveImportedDeclaration(missing, 'Missing'), undefined);
});

test('hover and definition retain imported alias and namespace contracts', async () => {
  const target = document('hover-types.ky', 'export type Shape = int;');
  const main = document('hover.ky', 'import type { Shape as Local } from "./hover-types.ky";\nvar value: Local;');
  const position = { line: 1, character: 12 };
  const hover = await hoverProvider.provideHover(main, position);
  assert.match(hover.contents.value, /type Shape = int/);
  const definition = await definitionProvider.provideDefinition(main, position);
  assert.equal(definition.uri.fsPath, target.fileName);
  assert.equal(definition.position.line, 0);
  const namespaced = document('hover-namespace.ky', 'import type * as Types from "./hover-types.ky";\ntype Shape = bool;\nvar value: Types.Shape;');
  const memberPosition = { line: 2, character: 19 };
  const member = await hoverProvider.provideHover(namespaced, memberPosition);
  assert.match(member.contents.value, /type Shape = int/);
  assert.equal((await definitionProvider.provideDefinition(namespaced, memberPosition)).uri.fsPath, target.fileName);
});

test('namespace exports include unsaved aliases and re-exports, excluding private types', async () => {
  document('completion-types.ky', 'export type Public = int;\ntype Private = bool;');
  const barrel = document('completion-barrel.ky', 'export type { Public as Alias } from "./completion-types.ky";\nexport type * from "./completion-types.ky";');
  assert.deepEqual((await exportedSymbols(barrel)).map(item => item.name).sort(), ['Alias', 'Public']);
  barrel.getText = () => 'export type Edited = string;';
  assert.deepEqual((await exportedSymbols(barrel)).map(item => item.name), ['Edited']);
});

test('bare package navigation follows native locks and path dependencies with compiler suffix priority', async () => {
  const fs = require('node:fs');
  const os = require('node:os');
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'kyna-navigation-'));
  try {
    fs.writeFileSync(path.join(root, 'kyna.toml'), '[project]\n');
    const main = document(path.join(root,'src/main.ky'), 'import type { Shape } from "geometry";');
    const manifest = document(path.join(root,'kyna.toml'), '[dependencies.shapes]\npath = "vendor/types"');
    const lock = document(path.join(root,'.kyna/native.lock'), 'schema = "kyna.native-lock/v1"\n[[package]]\nmodule_root = ".kyna/native/geometry-hash"');
    const target = document(path.join(root,'.kyna/native/geometry-hash/geometry.ky'), 'export type Shape = int;');
    assert.deepEqual(await resolveImportedDeclaration(main,'Shape'),{document:target,name:'Shape'});
    const typed = document(path.join(root,'vendor/types/shapes.kyna.d'), 'export type Shape = string;');
    document(path.join(root,'vendor/types/shapes.ky'), 'export type Shape = bool;');
    main.getText=()=> 'import type { Shape } from "shapes";';
    assert.deepEqual(await resolveImportedDeclaration(main,'Shape'),{document:typed,name:'Shape'});
    lock.getText=()=> 'schema = "kyna.native-lock/v1"\n[[package]]\nmodule_root = "../outside"';
    main.getText=()=> 'import type { Shape } from "geometry";';
    assert.equal(await resolveImportedDeclaration(main,'Shape'),undefined);
    manifest.getText=()=> '[broken';
    assert.equal(await resolveImportedDeclaration(main,'Shape'),undefined);
  } finally { fs.rmSync(root,{recursive:true,force:true}); }
});

test('directory packages expose declarations from each source file', async () => {
  const fs=require('node:fs'),os=require('node:os');
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'kyna-package-navigation-'));
  try {
    const packageRoot=path.join(root,'pkg');fs.mkdirSync(packageRoot);
    fs.writeFileSync(path.join(packageRoot,'a.ky'),'');fs.writeFileSync(path.join(packageRoot,'b.ky'),'');
    document(path.join(packageRoot,'a.ky'),'export type First = int;');
    const target=document(path.join(packageRoot,'b.ky'),'export type Second = string;');
    const main=document(path.join(root,'main.ky'),'import type { Second } from "./pkg";');
    assert.deepEqual(await resolveImportedDeclaration(main,'Second'),{document:target,name:'Second'});
  } finally {fs.rmSync(root,{recursive:true,force:true});}
});

test('HTTP completions and hover explain the operation with the same Kyna example', async () => {
  vscode.CompletionItem = class { constructor(label) { this.label = label; } };
  const { completionProvider } = require('../src/language-features');
  const source = document('http.ky', 'http.');
  const suggestions = await completionProvider.provideCompletionItems(source, {line:0, character:5});
  assert.deepEqual(suggestions.map(item => item.label).sort(), ['fetch','json','redirect','response','server','tryFetch']);
  for (const item of suggestions) {
    assert.match(item.detail, /^http\./);
    assert.ok(item.documentation.value.length > item.detail.length + 60);
  }
  const json = suggestions.find(item => item.label === 'json');
  const card = await hoverProvider.provideHover(document('handler.ky', 'return http.json({ id: 1 }, 201);'), {line:0, character:13});
  assert.equal(card.contents.value, json.documentation.value);
  assert.match(card.contents.value, /Content-Type/);
});

test('hover shows the actual implementation of an undocumented imported route registrar', async () => {
  document('routes.ky', 'export fn register(app: any): void {\n  app.get("/health", health.show);\n}\nconst outside = 1;');
  const main = document('server.ky', 'import "./routes.ky" as routes;\nroutes.register(app);');
  const card = await hoverProvider.provideHover(main, {line:1, character:9});
  assert.match(card.contents.value, /app.get\("\/health", health.show\)/);
  assert.doesNotMatch(card.contents.value, /outside/);
});

test('short and long type files supply imported field completions and documentation', async () => {
  for (const ext of ['t.ky','t.kyna']) {
    document('contracts-' + ext + '/ticket.' + ext, 'export intf Ticket {\n  # User-facing title.\n  title: str;\n}');
    const main = document('app.ky', 'import type { Ticket as Issue } from "./contracts-' + ext + '/ticket";\nfn show(item: Issue) { print(item.title); }');
    const character = main.lineAt(1).text.indexOf('title');
    const { completionProvider } = require('../src/language-features');
    const items = await completionProvider.provideCompletionItems(main, {line:1, character});
    assert.equal(items[0].label, 'title');
    const card = await hoverProvider.provideHover(main, {line:1, character:character+1});
    assert.ok(card.contents.value.includes('ticket.' + ext));
    assert.match(card.contents.value, /User-facing title/);
  }
});

test('profile distinguishes contract keys from the parameters supplying their values', async () => {
  const contract = document('types/user.t.ky', 'export intf UserSummary {\n  id: str;\n  displayName: str;\n}');
  const main = document('profile.ky', 'import type { UserSummary } from "./types/user.t.ky";\nfn profile(id: str, name: str): UserSummary {\n  return { id: id, displayName: name };\n}');
  for (const doc of [contract, main]) doc.positionAt = offset => {
    const lines = doc.getText().slice(0, offset).split('\n');
    return new Position(lines.length - 1, lines.at(-1).length);
  };
  const at = word => main.positionAt(main.getText().lastIndexOf(word));
  const returned = await hoverProvider.provideHover(main, at('return'));
  assert.match(returned.contents.value, /Expected: UserSummary/);
  assert.match(returned.contents.value, /Returns: +\{ id: str, displayName: str \}/);
  assert.match((await hoverProvider.provideHover(main, at('displayName'))).contents.value, /Value from name \(str\)/);
  const key = await definitionProvider.provideDefinition(main, at('displayName'));
  assert.equal(key.uri.fsPath, contract.fileName);
  assert.deepEqual(key.position, new Position(2, 2));
  const value = await definitionProvider.provideDefinition(main, at('name'));
  assert.deepEqual(value.position, new Position(1, 20));
  const empty = document('empty.ky','fn done(): void { return; }');
  assert.match((await hoverProvider.provideHover(empty,{line:0,character:20})).contents.value, /Returns: +void/);
});

test('unannotated object literal values describe their own types', async () => {
  const main = document('json-object.ky', 'const data = { "title": "hello world", count: 42, present: null };');
  for (const [value, signature] of [['world','"title": str'],['42','count: int'],['null','present: null']]) {
    const card = await hoverProvider.provideHover(main,{line:0,character:main.getText().indexOf(value)});
    assert.ok(card.contents.value.includes(signature));
  }
});

test('module paths and namespace uses open the source and show public exports', async () => {
  const target = document('todo-handler.ky', '# Return all todos.\nexport fn list(): any { return []; }\nexport const limit = 10;\nfn hidden(): void {}');
  const main = document('routes.ky', 'import "./todo-handler.ky" as todos;\ntodos.list();');
  for (const position of [{line:0, character:8}, {line:0, character:31}, {line:1, character:2}]) {
    assert.equal((await definitionProvider.provideDefinition(main, position)).uri.fsPath, target.fileName);
    const text = (await hoverProvider.provideHover(main, position)).contents.value;
    assert.match(text, /fn list/);
    assert.match(text, /const limit/);
    assert.doesNotMatch(text, /hidden/);
  }
  assert.match((await hoverProvider.provideHover(main, {line:1, character:8})).contents.value, /Return all todos/);
});

test('dynamic type and registered handler hovers explain their context', async () => {
  document('crud.ky', 'export fn create(req: any): any { return req; }');
  const routes = document('crud-routes.ky', 'import "./crud.ky" as todos;\nexport fn register(app: any): void {\n app.post("/todos", todos.create);\n}');
  const type = await hoverProvider.provideHover(routes, {line:1, character:25});
  assert.match(type.contents.value, /dynamic value/);
  const handler = await hoverProvider.provideHover(routes, {line:2, character:28});
  assert.match(handler.contents.value, /HTTP handler for POST \/todos/);
});

test('include navigation respects aliases, standard namespaces, comments and inferred names', async () => {
  const { moduleReference } = require('../src/import-navigation');
  const target = document('utils.kyna', 'export fn twice(n:int):int {return n*2;}');
  document('os.kyna', 'export fn local():void {}');
  for (const [statement, alias] of [['include utils;', 'utils'], ['include "./utils.kyna";', 'utils'],
      ['include "./utils.kyna" as lib;', 'lib'], ['include utils as lib;', 'lib']]) {
    const main = document('include.kyna', statement + '\n' + alias + '.twice(3);');
    assert.equal(moduleReference(main, new Position(0, 2)), statement.includes('"') ? './utils.kyna' : 'utils');
    assert.deepEqual(await resolveImportedDeclaration(main, 'twice', alias), { document: target, name: 'twice' });
    const def = await definitionProvider.provideDefinition(main, new Position(1, alias.length + 2));
    assert.equal(def.uri.fsPath, target.fileName);
  }
  const main = document('builtin.kyna', 'include os;\n// include utils;\nprint("include utils;");');
  assert.equal(await resolveImportedDeclaration(main, 'local', 'os'), undefined);
  assert.equal(await resolveImportedDeclaration(main, 'twice', 'utils'), undefined);
});

test('namespace completions read include and import exports and hide private names', async () => {
  vscode.CompletionItem = class { constructor(label) { this.label = label; } };
  const { completionProvider } = require('../src/language-features');
  document('counts.kyna', 'export fn next(n:int):int {return n+1;}\nvar hidden=1;');
  for (const declaration of ['include counts;', 'include "./counts.kyna";',
      'import "./counts.kyna" as counts;', 'import * as counts from "./counts.kyna";']) {
    const main = document('counts-main.kyna', declaration + '\ncounts.');
    const items = await completionProvider.provideCompletionItems(main, new Position(1, 7));
    assert.deepEqual(items.map(item => item.label), ['next']);
    assert.match(items[0].documentation.value, /counts/);
  }
});

test('compiler hover follows parameter uses, shadowing, inference, unions and unsaved imports', async t => {
  const fs = require('node:fs');
  const os = require('node:os');
  const cli = process.env.KYNA_TEST_CLI || path.resolve(__dirname, '../../../target/debug', process.platform === 'win32' ? 'ky.exe' : 'ky');
  assert.ok(fs.existsSync(cli), 'build ky or set KYNA_TEST_CLI to run compiler integration');
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'kyna-types-'));
  const { compilerTypes } = require('../src/compiler-types');
  const workspace = vscode.workspace;
  const make = (file, source) => {
    const doc = document(path.join(root, file), source);
    Object.assign(doc, { version: 1, languageId: 'kyna', isDirty: true });
    doc.uri.scheme = 'file';
    return doc;
  };
  const lib = make('lib.ky', 'export const limit = 42;');
  fs.writeFileSync(lib.fileName, 'export const limit = false;');
  const source = [
    'import {limit as max} from "./lib.ky";',
    'fn first(letter: char): char { return letter; }',
    'fn read(): void {',
    '  const n = 42;',
    '  if (true) { const n = 3.5; print(n); }',
    '  print("😀", n, max);',
    '}',
    'const maybe: int | null = null;',
    'const mixed = if (true) {1} else {1.5};',
    'print(maybe, mixed);'
  ];
  const doc = make('main.ky', source.join('\n'));
  workspace.textDocuments = [doc, lib];
  workspace.getConfiguration = () => ({ get: () => cli });
  async function hover(line, name) {
    const column = source[line].lastIndexOf(name);
    const result = await hoverProvider.provideHover(doc, { line, character: column });
    return result?.contents.value;
  }
  try {
    assert.match(await hover(1, 'letter'), /letter: char.*parameter\s*main.ky:2/s);
    assert.match(await hover(4, 'n);'), /n: float.*main.ky:5/s);
    assert.match(await hover(5, 'n,'), /n: int.*main.ky:4/s);
    assert.match(await hover(5, 'max'), /max: int.*lib.ky:1/s);
    assert.match(await hover(9, 'maybe'), /maybe: int \| null/);
    assert.match(await hover(9, 'mixed'), /mixed: num/);
    lib.getText = () => 'export const limit = "new";';
    ++lib.version;
    compilerTypes.invalidate();
    assert.match(await hover(5, 'max'), /max: str.*lib.ky:1/s);
  } finally {
    compilerTypes.dispose();
    delete workspace.getConfiguration;
    delete workspace.textDocuments;
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('compiler type lookup shares one request per version and discards stale responses', async () => {
  const { createTypeLookup } = require('../src/compiler-types');
  const doc = document('types-cached.ky', '😀 value');
  doc.uri.scheme = 'file';
  doc.version = 1;
  const requests = [];
  const lookup = createTypeLookup((_, signal) => new Promise(resolve => requests.push({ signal, resolve })));
  const first = lookup.at(doc, 3);
  const same = lookup.at(doc, 3);
  assert.equal(requests.length, 1);
  requests[0].resolve([{ start: 5, type: 'int' }]);
  assert.equal((await first).type, 'int');
  assert.equal((await same).type, 'int');
  assert.equal((await lookup.at(doc, 3)).type, 'int');
  assert.equal(requests.length, 1);
  doc.version++;
  const stale = lookup.at(doc, 3);
  doc.version++;
  const latest = lookup.at(doc, 3);
  assert.equal(requests.length, 3);
  assert.equal(requests[1].signal.aborted, true);
  requests[1].resolve([{ start: 5, type: 'str' }]);
  requests[2].resolve([{ start: 5, type: 'float' }]);
  assert.equal(await stale, undefined);
  assert.equal((await latest).type, 'float');
  lookup.dispose();
});
