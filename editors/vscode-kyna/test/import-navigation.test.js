// Verify imported types, aliases, re-exports, visibility, and unsaved modules.
const test = require('node:test');
const assert = require('node:assert/strict');
const Module = require('node:module');
const path = require('node:path');
const documents = new Map();
function document(file, text) {
  const doc = { fileName: path.resolve('/project', file), getText: range => range ? text.split('\n')[range.start.line].slice(range.start.character, range.end.character) : text,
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
class MarkdownString {
  appendText(text) { this.value += text; }
  appendCodeblock(text) { this.value += text; }
 constructor(value = '') { this.value = value; } appendMarkdown(value) { this.value += value; } }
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
const { hoverProvider, definitionProvider, completionProvider, signatureProvider } = require('../src/language-features');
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

test('server options and signature help survive a multiline backend comment', async () => {
  class Item { constructor(label) { this.label = label; } }
  Object.assign(vscode, { CompletionItem: Item, SnippetString: Item, SignatureHelp: Item,
    SignatureInformation: Item, ParameterInformation: Item });
  const text = 'const app = http.server(\n  # server (options);\n  { port: 8080,\n    h';
  const source = document('app.kyna', text);
  source.offsetAt = () => text.length;
  const items = await completionProvider.provideCompletionItems(source, {});
  assert.deepEqual(items.map(item => [item.label, item.detail]), [['host', 'host: str']]);
  const help = signatureProvider.provideSignatureHelp(source, {});
  assert.equal(help.activeSignature, 1);
  assert.equal(help.signatures[1].parameters.length, 1);
  assert.match(help.signatures[1].label, /host.*str.*port.*int/);
});

test('quoted imports and route URLs navigate to their source', async () => {
  const home = document('home.kyna', '# Return the landing page.\nexport fn show(request: any): any {}');
  const routes = document('routes.ky', 'import "./home.kyna" as home;\napp.get("/index.html", home.show);');
  for (const [line, character, expected] of [[0,12,0],[1,13,1]]) {
    const result = await definitionProvider.provideDefinition(routes,{line, character});
    assert.equal(result.uri.fsPath,home.fileName);
    assert.equal(result.position.line,expected);
  }
});

test('closing punctuation and object keys describe the enclosing builtin; literals describe their type', async () => {
  const source = 'http.server({\n  host: ")", port: 3100\n});\nconst letter = \'a\';';
  const doc = document('builtin-hover.ky', source);
  for (const [line,character,expected] of [[0,12,/http\.server/],[1,3,/port: int/],[2,1,/Built-in function/],[1,20,/Integer/],[3,16,/One character/]]) {
    const hover = await hoverProvider.provideHover(doc,{line,character});
    assert.match(hover.contents.value, expected);
  }
});

test('request logger explains both console and log, with an example', async () => {
  const doc = document('logger.ky', 'console.log(request.method, request.path);');
  for (const [character, expected] of [[3,/Built-in namespace/],[9,/\.log\(\.\.\.values: any\): void/]]) {
    const result = await hoverProvider.provideHover(doc,{line:0,character});
    assert.match(result.contents.value,expected);
    assert.match(result.contents.value,/console\.log\(request\.method, request\.path\);/);
  }
});

test('default import navigates and shows the factory signature under a local alias', async () => {
  const app = document('app.kyna', 'export default fn createApp(): any { return http.server(); }');
  const main = document('entry.kyna', 'import makeServer from "./app.kyna";\nconst app = makeServer();');
  const at = {line:1,character:15};
  assert.equal((await definitionProvider.provideDefinition(main,at)).uri.fsPath,app.fileName);
  assert.match((await hoverProvider.provideHover(main,at)).contents.value,/fn createApp\(\) → any/);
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

test('compiler hover follows parameter uses, shadowing, inference, unions and unsaved imports', async () => {
  const fs = require('node:fs');
  const os = require('node:os');
  const cli = process.env.KYNA_TEST_CLI ? path.resolve(process.env.KYNA_TEST_CLI) : path.resolve(__dirname, '../../../target/debug', process.platform === 'win32' ? 'ky.exe' : 'ky');
  assert.ok(fs.existsSync(cli), 'build ky or set KYNA_TEST_CLI to run compiler integration');
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'kyna-types-'));
  const { compilerTypes } = require('../src/compiler-types');
  const workspace = vscode.workspace;
  const make = (file, source) => {
    const doc = document(path.join(root, file), source);
    Object.assign(doc, { version: 1, languageId: 'kyna', isDirty: true });
    doc.uri.scheme = 'file';
    doc.offsetAt = ({line, character}) => source.split('\n').slice(0,line).reduce((sum,s) => sum+s.length+1,character);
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
    assert.match(await hover(1, 'letter'), /letter: char.*parameter declared in main.ky at line 2/s);
    assert.match(await hover(4, 'n);'), /n: float.*main.ky at line 5/s);
    assert.match(await hover(5, 'n,'), /n: int.*main.ky at line 4/s);
    assert.match(await hover(5, 'max'), /max: int.*lib.ky at line 1/s);
    assert.match(await hover(9, 'maybe'), /maybe: int \| null/);
    assert.match(await hover(9, 'mixed'), /mixed: num/);
    lib.getText = () => 'export const limit = "new";';
    ++lib.version;
    compilerTypes.invalidate();
    assert.match(await hover(5, 'max'), /max: str.*lib.ky at line 1/s);
  } finally {
    compilerTypes.dispose();
    delete workspace.getConfiguration;
    delete workspace.textDocuments;
    fs.rmSync(root, { recursive: true, force: true });
  }
});
