// Owns completion, symbols, hover, navigation, and language code lenses.
const vscode = require('vscode');
const path = require('path');
const { compilerTypes } = require('./compiler-types');
const { indexDocument } = require('./return-context');
const { memberIndex, maskSource, bindingType } = require('./member-index');
const { wordCompletions, namespaceMembers } = require('./language-catalog');
const { findProjectRoot } = require('./project-context');
const { namespacePath, moduleReference, resolveImportedDeclaration, openModule, exportedSymbols } = require('./import-navigation');
const { httpMembers, http } = require('./http-help');

function memberDocumentation([signature, description, example]) {
  const markdown = new vscode.MarkdownString();
  markdown.appendCodeblock(signature, 'kyna');
  markdown.appendMarkdown('\n\n');
  markdown.appendText(description);
  if (example) {
    markdown.appendMarkdown('\n\n');
    markdown.appendCodeblock(example, 'kyna');
  }
  return markdown;
}

function declaredSymbols(text) {
  const symbols = [];
  const expression = /\b(class|intf|type|fn|func|var|const|let|set)\s+([A-Za-z_][A-Za-z0-9_]*)/g;
  for (const match of maskSource(text).matchAll(expression)) {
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
  if (!/\b(?:import\s+(?:type\s+)?|include\s+|from\s+)"[^"]*$/.test(before)) return null;
  const files = await vscode.workspace.findFiles('**/*.{ky,kyna,ky.d,kyna.d,d.ky}', '**/{node_modules,build,build-*}/**', 300);
  return files.map(uri => {
    let relative = path.relative(path.dirname(document.fileName), uri.fsPath).replace(/\\/g, '/');
    if (!relative.startsWith('.')) relative = `./${relative}`;
    const item = new vscode.CompletionItem(relative, vscode.CompletionItemKind.File);
    item.insertText = relative;
    item.detail = 'Kyna module';
    return item;
  });
}

async function receiverMembers(document, receiver, position) {
  const source = document.getText();
  const offset = document.offsetAt(position);
  const local = memberIndex(source, receiver, offset);
  if (local) return { document, members:local };
  const type = bindingType(maskSource(source.slice(0, offset)), receiver);
  if (!type) return;
  const imported = await resolveImportedDeclaration(document, type);
  if (!imported) return;
  const members = memberIndex(imported.document.getText(), undefined, 0, imported.name);
  if (members) return { document:imported.document, members };
}

async function importedMemberCompletions(document, position) {
  const before = document.lineAt(position.line).text.slice(0, position.character);
  const receiver = before.match(/([A-Za-z_][A-Za-z0-9_]*)\.(?:[A-Za-z_][A-Za-z0-9_]*)?$/)?.[1];
  if (!receiver) return null;
  const source = document.getText();
  const typed = (await receiverMembers(document, receiver, position))?.members;
  if (typed) return [...typed].map(([name, member]) => completionItem([name,
    member.label === 'method' ? vscode.CompletionItemKind.Method : vscode.CompletionItemKind.Field,
    member.owner + '.' + member.signature]));
  const specifier = namespacePath(source, receiver);
  const catalog = !specifier && httpMembers(receiver, maskSource(source.slice(0, document.offsetAt(position))));
  if (catalog) return Object.entries(catalog).map(([name, entry]) => {
    const kind = entry[0].includes('(') ? vscode.CompletionItemKind.Method : vscode.CompletionItemKind.Property;
    const item = completionItem([name, kind, entry[0]]);
    item.documentation = memberDocumentation(entry);
    return item;
  });
  if (!specifier && Object.hasOwn(namespaceMembers, receiver))
    return namespaceMembers[receiver].map(name => completionItem([
      name, vscode.CompletionItemKind.Method, `Kyna ${receiver} operation`
    ]));
  if (!specifier && receiver === 'https') {
    const correction = completionItem(['http', vscode.CompletionItemKind.Module,
      'Use http for both HTTP and HTTPS URLs']);
    correction.filterText = before.slice(before.lastIndexOf('.') + 1) || 'http';
    const dot = before.lastIndexOf('.');
    correction.range = new vscode.Range(position.line, dot + 1, position.line, position.character);
    correction.additionalTextEdits = [vscode.TextEdit.delete(new vscode.Range(position.line, dot - 1, position.line, dot))];
    correction.insertText = '';
    correction.command = { command: 'editor.action.triggerSuggest', title: 'Show HTTP operations' };
    return [correction];
  }
  if (!specifier) return null;
  try {
    const target = await openModule(document, specifier);
    if (!target) return [];
    const declarations = collectDeclarations(target.getText());
    return (await exportedSymbols(target)).map(({name, kind}) => {
      const info = declarations.get(name);
      const item = completionItem([
        name,
        kind === 'fn' || kind === 'func' ? vscode.CompletionItemKind.Function
          : kind === 'intf' || kind === 'type' ? vscode.CompletionItemKind.Interface : vscode.CompletionItemKind.Field,
        `Exported ${kind} from ${specifier}`
      ]);
      if (info) {
        item.detail = info.signature;
        const card = new vscode.MarkdownString();
        card.appendText(specifier + (info.doc ? '\n\n' + info.doc : ''));
        item.documentation = card;
      }
      return item;
    });
  } catch (_) {
    return [];
  }
}

const signatureProvider = {
  provideSignatureHelp(document, position) {
    const before = document.getText().slice(0, document.offsetAt(position));
    const call = before.match(/\b([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)?)\(\s*([^();]*)$/);
    if (!call) return undefined;
    const [, name, argumentsText] = call;
    const declaration = collectDeclarations(document.getText()).get(name);
    const [receiver, method] = name.split('.');
    const catalog = method && httpMembers(receiver, maskSource(before));
    const entry = catalog && Object.hasOwn(catalog, method) && catalog[method];
    const signatures = name === 'http.server'
      ? ['http.server()', 'http.server(options: object)']
      : entry ? [entry[0]] : declaration?.label === 'function' ? [declaration.signature] : [];
    if (!signatures.length) return undefined;
    const help = new vscode.SignatureHelp();
    help.signatures = signatures.map(label => {
      const signature = new vscode.SignatureInformation(label, entry ? entry[1] : undefined);
      const parameters = label.match(/\(([^)]*)\)/)?.[1];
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
    const before = document.getText().slice(0, document.offsetAt(position));
    if (/\bhttp\.server\(\s*$/.test(before))
      return [completionItem(['Server options', vscode.CompletionItemKind.Snippet,
        'Optional host and port. Project server settings take precedence.',
        '{ host: "${1:127.0.0.1}", port: ${2:3000} }'])];
    if (/\bhttp\.server\(\s*\{(?:[^{};]*,)?\s*\w*$/.test(before))
      return ['host', 'port'].map(name => completionItem([name,
        vscode.CompletionItemKind.Property, name === 'host' ? 'host: str' : 'port: int']));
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

async function contractField(document, field) {
  const type = field.fn?.expected;
  if (!type || !/^[A-Za-z_]\w*$/.test(type)) return;
  let origin = document;
  let members = memberIndex(origin.getText(), undefined, 0, type);
  if (!members) {
    const imported = await resolveImportedDeclaration(document, type);
    if (!imported) return;
    origin = imported.document;
    members = memberIndex(origin.getText(), undefined, 0, imported.name);
  }
  const member = members?.get(field.name);
  if (member) return { origin, member };
}

function declarationLink(card, document, line) {
  const label = path.basename(document.fileName) + ':' + line;
  // File fragments are handled natively by the editor and need no trusted commands.
  if (document.uri.with) {
    const href = document.uri.with({fragment: 'L' + line}).toString().replace(/\(/g,'%28').replace(/\)/g,'%29');
    card.appendMarkdown('\n\n[' + label.replace(/[\[\]]/g, '\\$&') + '](' + href + ')');
  } else card.appendText('\n' + label);
}

function fieldAt(index, offset) {
  return index.properties.get(offset) || (index.source[offset-1] === '"' && index.properties.get(offset-1));
}

const definitionProvider = {
  async provideDefinition(document, position) {
    const specifier = moduleReference(document, position);
    if (specifier) {
      const target = await openModule(document, specifier);
      const origin = target?.packageDocuments?.[0] || target;
      return origin && new vscode.Location(origin.uri, new vscode.Position(0, 0));
    }
    const range = document.getWordRangeAtPosition(position);
    if (!range) return undefined;
    const name = document.getText(range);
    const index = indexDocument(document);
    const offset = document.offsetAt(range.start);
    const field = fieldAt(index, offset);
    if (field) {
      const target = await contractField(document, field);
      return target && new vscode.Location(target.origin.uri, target.origin.positionAt(target.member.offset));
    }
    const binding = index.parameters.get(offset);
    if (binding) return new vscode.Location(document.uri, document.positionAt(binding.offset));
    const local = declarationAt(document, name);

    const linePrefix = document.lineAt(position.line).text.slice(0, range.start.character);
    const receiver = linePrefix.match(/([A-Za-z_][A-Za-z0-9_]*)\.$/)?.[1];
    const target = receiver && await receiverMembers(document, receiver, position);
    const member = target?.members?.get(name);
    if (member) return new vscode.Location(target.document.uri, target.document.positionAt(member.offset));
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
  const modifiers = '(?:export\\s+|public\\s+|private\\s+|protected\\s+|static\\s+|override\\s+|final\\s+|abstract\\s+)*';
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
        signature = line.replace(/^export\s+/, '').replace(/;\s*$/, '');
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

function identifierHover(word, resolved, range) {
  const card = new vscode.MarkdownString();
  card.appendCodeblock(word + ': ' + resolved.type, 'kyna');
  card.appendText(resolved.kind);
  const at = resolved.declaration;
  declarationLink(card, { fileName: at.file, uri: vscode.Uri.file(at.file) }, at.line);
  return new vscode.Hover(card, range);
}

const hoverDetails = new Map(wordCompletions.map(([word, , detail]) => [word, detail]));
const hoverProvider = {
  async provideHover(document, position) {
    const specifier = moduleReference(document, position);
    if (specifier) {
      const target = await openModule(document, specifier);
      if (!target) return;
      const card = new vscode.MarkdownString();
      card.appendText(specifier);
      for (const file of target.packageDocuments || [target]) declarationLink(card, file, 1);
      const entries = await exportedSymbols(target);
      if (entries.length) card.appendCodeblock(entries.map(entry => entry.kind + ' ' + entry.name).join('\n'), 'kyna');
      return new vscode.Hover(card);
    }
    const index = indexDocument(document);
    const cursor = document.offsetAt(position);
    for (const [start, literal] of index.literals) {
      if (cursor >= start && cursor < start + literal.value.length) {
        const card = new vscode.MarkdownString();
        card.appendCodeblock(literal.name + ': ' + literal.type, 'kyna');
        card.appendText('Literal value: ' + literal.value);
        return new vscode.Hover(card);
      }
    }
    const range = document.getWordRangeAtPosition(position);
    if (!range) return undefined;
    const word = document.getText(range);
    const offset = document.offsetAt(range.start);
    if (word === 'any' && index.primitiveTypes.has(offset)) {
      return new vscode.Hover(memberDocumentation(['any',
        'A dynamic value. A parameter declared any accepts values of different types. The annotation does not describe which fields the value contains.',
        'fn echo(value: any): any { return value; }']), range);
    }
    const resolved = /^[A-Za-z_]\w*$/.test(word) ? await compilerTypes.at(document, offset) : undefined;
    if (resolved && resolved.kind !== 'function') return identifierHover(word, resolved, range);
    const returned = index.returns.get(offset);
    const field = fieldAt(index, offset);
    const binding = index.parameters.get(offset);
    if (returned || field || binding) {
      const card = new vscode.MarkdownString();
      if (returned) {
        card.appendText('Return from ' + returned.fn.name);
        card.appendCodeblock('Expected: ' + (returned.fn.expected || '(inferred by compiler)') +
          '\nReturns:  ' + (returned.actual || '(expression type unresolved)'), 'kyna');
        if (returned.expression) card.appendCodeblock(returned.expression, 'kyna');
      } else if (field) {
        const target = await contractField(document, field);
        card.appendCodeblock(target ? target.member.owner + '.' + target.member.signature :
          field.name + ': ' + (field.type || '?'), 'kyna');
        card.appendText('Value from ' + field.expression + (field.type ? ' (' + field.type + ')' : ''));
        if (target) declarationLink(card, target.origin, target.member.line);
      } else {
        card.appendCodeblock(binding.name + ': ' + binding.type, 'kyna');
        card.appendText(binding.kind || 'parameter');
      }
      return new vscode.Hover(card, range);
    }
    let fields = collectDeclarations(document.getText()).get(word);
    const prefix = document.lineAt(position.line).text.slice(0, range.start.character);
    const receiver = prefix.match(/([A-Za-z_][A-Za-z0-9_]*)\.$/)?.[1];
    let origin = document;
    if (receiver) {
      const target = await receiverMembers(document, receiver, position);
      fields = target?.members.get(word);
      if (fields) origin = target.document;
      if (fields) fields = { ...fields, doc: captureDocumentation(origin.getText().split('\n'), fields.line - 1) };
    }
    if (receiver && !fields) {
      if (receiver === 'json' && ['parse','stringify'].includes(word)) {
        const entry = word === 'parse'
          ? ['json.parse(text: str): any', 'Decode JSON text into a Kyna value.']
          : ['json.stringify(value: any): str', 'Encode a Kyna value as JSON text.'];
        return new vscode.Hover(memberDocumentation(entry), range);
      }
      const catalog = httpMembers(receiver, maskSource(document.getText().slice(0, document.offsetAt(position))));
      if (catalog && Object.hasOwn(catalog, word)) return new vscode.Hover(memberDocumentation(catalog[word]), range);
    }
    if (!fields) {
      const imported = await resolveImportedDeclaration(document, word, receiver);
      if (imported) {
        origin = imported.document;
        fields = collectDeclarations(origin.getText()).get(imported.name);
      }
    }
    if (fields) {
      const markdown = new vscode.MarkdownString();
      markdown.appendCodeblock(fields.signature, 'kyna');
      if (resolved) markdown.appendCodeblock(word + ': ' + resolved.type, 'kyna');
      markdown.appendText(fields.owner ? fields.label + ' of ' + fields.owner : fields.label);
      declarationLink(markdown, origin, fields.line);
      if (fields.label === 'function') {
        const i = index.tokens.findIndex(token => token.offset === offset);
        const head = index.tokens.slice(Math.max(0, i - (receiver ? 6 : 4)), i);
        if (head[0] && /^(get|post|put|patch|delete)$/.test(head[0].value) &&
            head[1]?.value === '(' && head[2]?.value.startsWith('"') && head[3]?.value === ',' &&
            index.tokens[i+1]?.value === ')') {
          markdown.appendText('\n\nHTTP handler for ' + head[0].value.toUpperCase() + ' ' + head[2].value.slice(1, -1));
        }
      }
      if (fields.doc) markdown.appendText('\n\n' + fields.doc);
      else if (fields.label === 'function') {
        const lines = origin.getText().split('\n');
        const start = fields.line - 1;
        const excerpt = [];
        let depth = 0;
        const structure = maskSource(lines.slice(start, start + 7).join('\n')).split('\n');
        for (const [index, code] of structure.entries()) {
          excerpt.push(lines[start + index]);
          depth += (code.match(/\{/g) || []).length - (code.match(/\}/g) || []).length;
          if (depth <= 0) break;
        }
        if (excerpt.length > 1 || structure[0].includes('{')) {
          markdown.appendMarkdown('\n\nImplementation\n\n');
          markdown.appendCodeblock(excerpt.join('\n') + (depth > 0 ? '\n…' : ''), 'kyna');
        }
      }
      return new vscode.Hover(markdown, range);
    }
    if (resolved) return identifierHover(word, resolved, range);
    if (!receiver && word === 'http') {
      const card = new vscode.MarkdownString('**http** · HTTP and HTTPS networking\n\n');
      for (const [name, entry] of Object.entries(http))
        card.appendMarkdown(`- \`${name}\` — ${entry[1].split('. ')[0]}.\n`);
      return new vscode.Hover(card, range);
    }
    const detail = hoverDetails.get(word);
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

const codeLensProvider = {
  provideCodeLenses(document) {
    const range = new vscode.Range(0, 0, 0, 0);
    const lenses = [
      new vscode.CodeLens(range, { command: 'kyna.runFile', title: '$(play) Run Kyna' }),
      new vscode.CodeLens(range, { command: 'kyna.checkFile', title: '$(check) Check Kyna' })
    ];
    if (findProjectRoot(document.fileName))
      lenses.push(new vscode.CodeLens(range,
        { command: 'kyna.devProject', title: '$(sync) Watch Project & Restart', arguments: [document.uri] }));
    return lenses;
  }
};

const manifestCodeLensProvider = {
  provideCodeLenses(document) {
    const range = new vscode.Range(0, 0, 0, 0);
    const argument = [document.uri];
    return [
      ['runProject', '$(play) Run'], ['devProject', '$(sync) Watch'],
      ['stopProject', '$(debug-stop) Stop'], ['generateIcons', '$(symbol-color) Generate Our Icons']
    ].map(([action, title]) => new vscode.CodeLens(range,
      { command: 'kyna.' + action, title, arguments: argument }));
  }
};

const manifestCompletionProvider = {
  provideCompletionItems(document, position) {
    const lines = document.getText().split(/\r?\n/);
    const prefix = lines[position.line].slice(0, position.character);
    if (!/^\s*(?:\[[\w-]*\]?|[\w-]*)$/.test(prefix)) return [];
    const headers = lines.map(line => line.match(/^\s*\[([\w.-]+)\]/)?.[1]);
    const start = headers.slice(0, position.line).findLastIndex(Boolean);
    const section = headers[start];
    const next = headers.findIndex((header, i) => i > position.line && header);
    const body = lines.slice(start + 1, next < 0 ? lines.length : next);
    const fields = {
      project: [['name', '"${1:app}"'], ['version', '"${1:0.1.0}"'], ['entry', '"${1:src/main.kyna}"'], ['template', '"${1:backend}"']],
      server: [['host', '"${1:127.0.0.1}"'], ['port', '${1:3000}']],
      scripts: [['check', '"ky check"'], ['test', '"ky check tests"']]
    };
    const definitions = Object.keys({...fields, dependencies: []})
      .filter(name => !headers.includes(name)).map(name => [name, '[' + name + ']']);
    if (!prefix.includes('[')) {
      for (const [name, value] of fields[section] || []) {
        if (!body.some(line => line.split('=')[0].trim() === name && line.includes('=')))
          definitions.push([name, name + ' = ' + value]);
      }
      if (section === 'dependencies') definitions.push(
        ['dependency-git', '${1:name} = { git = "${2:url}", rev = "${3:commit}" }'],
        ['dependency-path', '${1:name} = { path = "${2:../shared}" }']);
    }
    return definitions.map(([label, snippet]) => {
      const item = new vscode.CompletionItem(label, vscode.CompletionItemKind.Snippet);
      item.insertText = new vscode.SnippetString(snippet);
      item.range = new vscode.Range(position.line, prefix.length - prefix.trimStart().length,
        position.line, position.character + (lines[position.line][position.character] === ']' ? 1 : 0));
      item.detail = 'Kyna manifest';
      return item;
    });
  }
};


module.exports = { signatureProvider, completionProvider, definitionProvider, hoverProvider, symbolProvider, codeLensProvider, manifestCodeLensProvider, manifestCompletionProvider };
