// Owns completion, symbols, hover, and navigation.
const vscode = require('vscode');
const path = require('path');
const { describeBuiltin } = require('./builtin-docs');
const { compilerTypes } = require('./compiler-types');
const { contextAt } = require('./hover-context');
const fs = require('fs');
const { wordCompletions, namespaceMembers } = require('./language-catalog');
const { resolveImportedDeclaration, openModule, exportedSymbols } = require('./import-navigation');
function declaredSymbols(text) {
  const symbols = [];
  const expression = /\b(class|intf|type|fn|func|var|const|let|set)\s+([A-Za-z_][A-Za-z0-9_]*)/g;
  for (const match of text.matchAll(expression)) {
    const kinds = {
      class: vscode.CompletionItemKind.Class,
      intf: vscode.CompletionItemKind.Interface,
      type: vscode.CompletionItemKind.Interface,
      fn: vscode.CompletionItemKind.Function,
      func: vscode.CompletionItemKind.Function,
      var: vscode.CompletionItemKind.Variable,
      let: vscode.CompletionItemKind.Variable,
      const: vscode.CompletionItemKind.Constant,
      set: vscode.CompletionItemKind.Constant
    };
    symbols.push([match[2], kinds[match[1]], `Declared ${match[1]}`]);
  }
  return symbols;
}

function completionItem(definition) {
  const [label, kind, detail, snippet] = definition;
  const item = new vscode.CompletionItem(label, kind);
  item.detail = detail;
  if (snippet) item.insertText = new vscode.SnippetString(snippet);
  return item;
}

async function importPathCompletions(document, position) {
  const before = document.lineAt(position.line).text.slice(0, position.character);
  if (!/\b(?:import\s+(?:type\s+)?|from\s+)"[^"]*$/.test(before)) return null;
  const files = await vscode.workspace.findFiles('**/*.{ky,kyna,ky.d,kyna.d}', '**/{node_modules,build,build-*}/**', 300);
  return files.map(uri => {
    let relative = path.relative(path.dirname(document.fileName), uri.fsPath).replace(/\\/g, '/');
    if (!relative.startsWith('.')) relative = `./${relative}`;
    const item = new vscode.CompletionItem(relative, vscode.CompletionItemKind.File);
    item.insertText = relative;
    item.detail = 'Kyna module';
    return item;
  });
}

async function importedMemberCompletions(document, position) {
  const before = document.lineAt(position.line).text.slice(0, position.character);
  const receiver = before.match(/([A-Za-z_][A-Za-z0-9_]*)\.(?:[A-Za-z_][A-Za-z0-9_]*)?$/)?.[1];
  if (!receiver) return null;
  const source = document.getText();
  const escapedReceiver = receiver.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const serverBinding = new RegExp(
    `\\b(?:var|const|let|set)\\s+${escapedReceiver}(?:\\s*:[^=;]+)?\\s*=\\s*(?:http\\.server|[A-Za-z_][A-Za-z0-9_]*\\.createApp)\\s*\\(`
  );
  if (serverBinding.test(source))
    return ['get', 'post', 'put', 'patch', 'delete', 'use', 'listen'].map(name =>
      completionItem([name, vscode.CompletionItemKind.Method, `Kyna HTTP application method`])
    );
  if (namespaceMembers[receiver])
    return namespaceMembers[receiver].map(name => completionItem([
      name, vscode.CompletionItemKind.Method, `Kyna ${receiver} operation`
    ]));
  const responseBinding = new RegExp(
    `\\b(?:var|const|let|set)\\s+${escapedReceiver}(?:\\s*:[^=;]+)?\\s*=\\s*(?:fetch|http\\.fetch)\\s*\\(`
  );
  if (responseBinding.test(source))
    return ['ok', 'status', 'url', 'method', 'headers', 'text', 'json'].map(name =>
      completionItem([name, vscode.CompletionItemKind.Property, 'Kyna HTTP response member'])
    );
  const resultBinding = new RegExp(
    `\\b(?:var|const|let|set)\\s+${escapedReceiver}(?:\\s*:[^=;]+)?\\s*=\\s*(?:fetchResult|http\\.tryFetch)\\s*\\(`
  );
  if (resultBinding.test(source))
    return ['ok', 'response', 'error'].map(name =>
      completionItem([name, vscode.CompletionItemKind.Property, 'Kyna non-throwing HTTP result member'])
    );
  const declaration = source.match(new RegExp(`\\bimport\\s+(?:type\\s+)?"([^"]+)"\\s+as\\s+${escapedReceiver}\\s*;`))
    || source.match(new RegExp(`\\bimport\\s+(?:type\\s+)?\\*\\s+as\\s+${escapedReceiver}\\s+from\\s+"([^"]+)"\\s*;`));
  if (!declaration) return null;
  try {
    const target = await openModule(document, declaration[1]);
    if (!target) return [];
    return (await exportedSymbols(target)).map(({name, kind}) => completionItem([
      name,
      kind === 'fn' || kind === 'func' ? vscode.CompletionItemKind.Function
        : kind === 'intf' || kind === 'type' ? vscode.CompletionItemKind.Interface : vscode.CompletionItemKind.Field,
      `Exported ${kind} from ${declaration[1]}`
    ]));
  } catch (_) {
    return [];
  }
}

const serverOptionsHelp = 'Optional settings: host (str, default "127.0.0.1") and port (int, default 3000). Project [server] settings in kyna.toml take precedence.';

function callPrefix(document, position) {
  // Keep quoted punctuation out of argument matching and ignore Kyna line comments.
  return document.getText().slice(0, document.offsetAt(position))
    .replace(/"(?:\\.|[^"\\])*"|#[^\n]*/g, token => token.startsWith('#') ? ' ' : '""');
}

const signatureProvider = {
  provideSignatureHelp(document, position) {
    const before = callPrefix(document, position);
    const call = before.match(/\b([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)?)\(\s*([^();]*)$/);
    if (!call) return undefined;
    const [, name, argumentsText] = call;
    const declaration = collectDeclarations(document.getText()).get(name);
    const signatures = name === 'http.server'
      ? ['http.server()', 'http.server(options: { host?: str, port?: int })']
      : declaration?.label === 'function' ? [declaration.signature] : [];
    if (!signatures.length) return undefined;
    const help = new vscode.SignatureHelp();
    help.signatures = signatures.map(label => {
      const signature = new vscode.SignatureInformation(label);
      const parameters = label.match(/\(([^)]*)\)/)?.[1];
      if (name === 'http.server') {
        signature.documentation = serverOptionsHelp;
        signature.parameters = parameters ? [new vscode.ParameterInformation(parameters, serverOptionsHelp)] : [];
        return signature;
      }
      signature.parameters = parameters ? parameters.split(',').map(
        parameter => new vscode.ParameterInformation(parameter.trim())) : [];
      return signature;
    });
    help.activeSignature = signatures.length > 1 && argumentsText.trim() ? 1 : 0;
    help.activeParameter = Math.min(argumentsText.split(',').length - 1,
      Math.max(0, help.signatures[help.activeSignature].parameters.length - 1));
    return help;
  }
};

const completionProvider = {
  async provideCompletionItems(document, position) {
    const before = callPrefix(document, position);
    if (/\bhttp\.server\(\s*$/.test(before))
      return [completionItem(['Server options', vscode.CompletionItemKind.Snippet,
        'Optional host and port. Project server settings take precedence.',
        '{ host: "${1:127.0.0.1}", port: ${2:3000} }'])];
    const options = before.match(/\bhttp\.server\(\s*\{((?:[^{};]*,)?\s*\w*)$/);
    if (options) {
      const assigned = new Set(Array.from(options[1].matchAll(/(?:^|,)\s*(host|port)\s*:/g), match => match[1]));
      return ['host', 'port'].filter(name => !assigned.has(name)).map(name => completionItem([
        name, vscode.CompletionItemKind.Property, name === 'host' ? 'host: str' : 'port: int',
        name === 'host' ? 'host: "${1:127.0.0.1}"' : 'port: ${1:3000}'
      ]));
    }
    const paths = await importPathCompletions(document, position);
    if (paths) return paths;
    const members = await importedMemberCompletions(document, position);
    if (members) return members;
    return [...wordCompletions, ...declaredSymbols(document.getText())].map(completionItem);
  }
};

function declarationAt(document, name) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const expression = new RegExp(`\\b(?:class|intf|type|fn|func|var|const|let|set)\\s+${escaped}\\b`);
  for (let line = 0; line < document.lineCount; line += 1) {
    const match = document.lineAt(line).text.match(expression);
    if (match) {
      const column = document.lineAt(line).text.indexOf(name, match.index);
      return new vscode.Location(document.uri,
        new vscode.Position(line, Math.max(0, column)));
    }
  }
  return undefined;
}

// Resolve the quoted URL to its handler, imports to modules, and asset literals
// to files relative to the manifest (the working directory used by ky run).
async function literalTarget(document, position) {
  const line = document.lineAt(position.line).text;
  for (const match of line.matchAll(/"([^"\n]+)"/g)) {
    if (position.character <= match.index || position.character > match.index + match[1].length) continue;
    const prefix = line.slice(0, match.index);
    const value = match[1];
    if (/^\s*(?:import|export)\b/.test(prefix)) {
      const target = await openModule(document, value);
      if (target?.uri) return new vscode.Location(target.uri, new vscode.Position(0, 0));
    }
    if (/\.\s*(?:get|post|put|patch|delete)\(\s*$/.test(prefix)) {
      const handler = line.slice(match.index + match[0].length).match(/^\s*,\s*(\w+)\.(\w+)/);
      if (handler) {
        const target = await resolveImportedDeclaration(document, handler[2], handler[1]);
        if (target) return declarationAt(target.document, target.name);
      }
    }
    if (/(?:readFile|asset)\(\s*$/.test(prefix)) {
      const root = require('./project-context').findProjectRoot(document.fileName);
      if (!root) continue;
      const file = path.resolve(root, value);
      if (file.startsWith(root + path.sep) && fs.statSync(file, { throwIfNoEntry: false })?.isFile())
        return new vscode.Location(vscode.Uri.file(file), new vscode.Position(0, 0));
    }
  }
}

const definitionProvider = {
  async provideDefinition(document, position) {
    const target = await literalTarget(document, position);
    if (target) return target;
    const range = document.getWordRangeAtPosition(position);
    if (!range) return undefined;
    const name = document.getText(range);
    const local = declarationAt(document, name);

    const linePrefix = document.lineAt(position.line).text.slice(0, range.start.character);
    const receiver = linePrefix.match(/([A-Za-z_][A-Za-z0-9_]*)\.$/)?.[1];
    if (local && !receiver) return local;
    const imported = await resolveImportedDeclaration(document, name, receiver);
    return imported ? declarationAt(imported.document, imported.name) : undefined;
  }
};

const kynaKeywords = new Set(wordCompletions.map(([word]) => word));

function captureDocumentation(lines, index) {
  const docs = [];
  for (let cursor = index - 1; cursor >= 0; cursor -= 1) {
    const trimmed = lines[cursor].trim();
    if (trimmed === '') continue;
    const comment = trimmed.match(/^#\s?(.*)$/);
    if (!comment) break;
    docs.unshift(comment[1]);
  }
  return docs.join('\n\n');
}

function collectDeclarations(text) {
  const declarations = new Map();
  const lines = text.split('\n');
  const modifiers = '(?:export\\s+|default\\s+|public\\s+|private\\s+|protected\\s+|static\\s+|override\\s+|final\\s+|abstract\\s+)*';
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index].trim();
    const declaration = line.match(
      new RegExp(`^${modifiers}(class|intf|type|fn|func|var|const|let|set)\\s+([A-Za-z_][A-Za-z0-9_]*)\\s*(.*)$`)
    );
    if (declaration) {
      const [, kind, name, rest] = declaration;
      let label, signature;
      if (kind === 'class' || kind === 'intf') {
        label = kind === 'class' ? 'class' : 'interface';
        const parent = rest.match(/extends\s+([A-Za-z_][A-Za-z0-9_]*)/);
        const generic = rest.match(/^\s*<[^>]+>/)?.[0].trim() || '';
        signature = `${kind} ${name}${generic}${parent ? ` extends ${parent[1]}` : ''}`;
      } else if (kind === 'type') {
        label = 'type alias';
        const target = rest.trim().replace(/;.*$/, '');
        signature = `type ${name}${target.startsWith('<') ? '' : ' '}${target}`;
      } else if (kind === 'fn' || kind === 'func') {
        label = 'function';
        const params = rest.match(/^\s*\(([^)]*)\)/);
        const tail = params ? rest.slice(params.index + params[0].length) : rest;
        const returns = tail.match(/^\s*:\s*([^;{]+)/);
        signature = `fn ${name}(${params ? params[1].trim() : ''})`
          + (returns ? ` → ${returns[1].trim()}` : '');
      } else {
        label = kind;
        const type = rest.match(/:\s*([^=;]+)/);
        signature = name + (type ? ` : ${type[1].trim()}` : '');
      }
      declarations.set(name, {
        label,
        signature,
        line: index + 1,
        doc: captureDocumentation(lines, index)
      });
      continue;
    }
    const field = line.match(
      new RegExp(`^${modifiers}([A-Za-z_][A-Za-z0-9_]*)\\s*:\\s*([^;={}]+)\\s*(=.*)?;`)
    );
    if (field && !kynaKeywords.has(field[1])) {
      const [, name, type] = field;
      declarations.set(name, {
        label: 'field',
        signature: `${name} : ${type.trim()}`,
        line: index + 1,
        doc: captureDocumentation(lines, index)
      });
      continue;
    }
    const method = line.match(
      new RegExp(`^${modifiers}([A-Za-z_][A-Za-z0-9_]*)\\s*\\(([^)]*)\\)\\s*(?::\\s*([^;{]+))?\\s*(?:;|\\{)`)
    );
    if (method && !kynaKeywords.has(method[1])) {
      const [, name, params, returns] = method;
      declarations.set(name, {
        label: name === 'init' ? 'constructor' : 'method',
        signature: `${name}(${params.trim()})` + (returns ? ` → ${returns.trim()}` : ''),
        line: index + 1,
        doc: captureDocumentation(lines, index)
      });
    }
  }
  return declarations;
}

const hoverDetails = new Map(wordCompletions.map(([word, , detail]) => [word, detail]));
const hoverProvider = {
  async provideHover(document, position) {
    const target = await literalTarget(document, position);
    if (target) return new vscode.Hover(new vscode.MarkdownString("**Source** · " + path.relative(path.dirname(document.fileName), target.uri.fsPath) + "\n\nGo to Definition opens this file."));
    const context = contextAt(document, position);
    if (context) return new vscode.Hover(new vscode.MarkdownString(context));
    const range = document.getWordRangeAtPosition(position);
    if (!range) return undefined;
    const word = document.getText(range);
    if (document.uri?.scheme === 'file' && /^[A-Za-z_]\w*$/.test(word)) {
      const version = document.version;
      const resolved = await compilerTypes.at(document, document.offsetAt(range.start));
      if (document.version !== version || document.isClosed) return;
      if (resolved && resolved.kind !== 'function') {
        const card = new vscode.MarkdownString();
        card.appendCodeblock(word + ': ' + resolved.type, 'kyna');
        const at = resolved.declaration;
        card.appendText(resolved.kind + ' declared in ' + path.basename(at.file) + ' at line ' + at.line);
        return new vscode.Hover(card, range);
      }
    }
    let fields = collectDeclarations(document.getText()).get(word);
    const prefix = document.lineAt(position.line).text.slice(0, range.start.character);
    const receiver = prefix.match(/([A-Za-z_][A-Za-z0-9_]*)\.$/)?.[1];
    if (receiver === 'http' && word === 'server')
      return new vscode.Hover(new vscode.MarkdownString(serverOptionsHelp), range);
    if (receiver) fields = undefined;
    if (receiver || !fields) {
      const imported = await resolveImportedDeclaration(document, word, receiver);
      if (imported) fields = collectDeclarations(imported.document.getText()).get(imported.name);
    }
    if (fields) {
      const markdown = new vscode.MarkdownString();
      markdown.appendMarkdown(`*${fields.label}*\n\n` + '```kyna\n' + fields.signature + '\n```\n\n');
      if (fields.doc) markdown.appendMarkdown(fields.doc + '\n\n');
      markdown.appendMarkdown(`Declared at line ${fields.line}.`);
      return new vscode.Hover(markdown, range);
    }
    const builtin = describeBuiltin(receiver ? receiver + '.' + word : word);
    if (builtin) return new vscode.Hover(new vscode.MarkdownString(builtin), range);
    if (!receiver && word === 'console') return new vscode.Hover(new vscode.MarkdownString(
      '*Built-in namespace*\n\n`console`\n\nWrite values to the terminal with `log`.\n\n**Example**\n\n```kyna\nconsole.log(request.method, request.path);\n```'), range);
    const detail = receiver ? undefined : hoverDetails.get(word);
    if (detail) return new vscode.Hover(new vscode.MarkdownString(`**${word}** — ${detail}`), range);
    return undefined;
  }
};

const symbolProvider = {
  provideDocumentSymbols(document) {
    const symbols = [];
    const expression = /\b(class|intf|type|fn|func|var|const|let|set)\s+([A-Za-z_][A-Za-z0-9_]*)/g;
    for (let line = 0; line < document.lineCount; line += 1) {
      const text = document.lineAt(line).text;
      for (const match of text.matchAll(expression)) {
        const kinds = {
          class: vscode.SymbolKind.Class,
          intf: vscode.SymbolKind.Interface,
          type: vscode.SymbolKind.Interface,
          fn: vscode.SymbolKind.Function,
          func: vscode.SymbolKind.Function,
          var: vscode.SymbolKind.Variable,
          let: vscode.SymbolKind.Variable,
          const: vscode.SymbolKind.Constant,
          set: vscode.SymbolKind.Constant
        };
        const start = new vscode.Position(line, match.index);
        const end = new vscode.Position(line, match.index + match[0].length);
        symbols.push(new vscode.DocumentSymbol(match[2], match[1], kinds[match[1]],
          new vscode.Range(start, end), new vscode.Range(start, end)));
      }
    }
    return symbols;
  }
};

const manifestCompletionProvider = {
  provideCompletionItems() {
    const definitions = [
      ['project', '[project]\nname = "${1:app}"\nversion = "${2:0.1.0}"\nentry = "${3:src/main.kyna}"\ntemplate = "${4:backend}"'],
      ['server', '[server]\nhost = "${1:127.0.0.1}"\nport = ${2:3000}'],
      ['scripts', '[scripts]\ncheck = "ky check"\ntest = "ky check tests"'],
      ['dependency-git', '${1:name} = { git = "${2:https://github.com/example/project.git}", rev = "${3:commit}" }'],
      ['dependency-path', '${1:name} = { path = "${2:../shared}" }']
    ];
    return definitions.map(([label, snippet]) => {
      const item = new vscode.CompletionItem(label, vscode.CompletionItemKind.Snippet);
      item.insertText = new vscode.SnippetString(snippet);
      item.detail = 'Kyna manifest block';
      return item;
    });
  }
};


module.exports = { signatureProvider, completionProvider, definitionProvider, hoverProvider, symbolProvider, manifestCompletionProvider };
