const { needsSemicolon } = require('./src/statement-ending');
// Owns extension activation and subscriptions.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');

const languageSelector = { language: 'kyna', scheme: 'file' };
const manifestSelector = { language: 'kyna-manifest', scheme: 'file' };
const { executable } = require('./src/cli');
const { compilerTypes } = require('./src/compiler-types');
const { createDiagnostics } = require('./src/diagnostics');
const { validate, scheduleValidation, closeDocument, disposeValidation, dependencyChanged } = createDiagnostics(executable);
const { createDocumentCommands } = require('./src/document-commands');
const { findProjectRoot, resolveProjectRoot } = require('./src/project-context');
const { projectRuns, stopProject, generateIcons, openRouteHandler, openRequest, runProjectTask, openManifest, openProjectFile, openRouteEndpoint, generateRoute, configureProject } = require('./src/project-commands');
const { KynaProjectProvider, KynaRoutesProvider, projectDecorations } = require('./src/project-views');
const { signatureProvider, completionProvider, definitionProvider, hoverProvider, symbolProvider, codeLensProvider, manifestCodeLensProvider, manifestCompletionProvider } = require('./src/language-features');

function activate(context) {
  const { indexDocument } = require('./src/return-context');
  const legend = new vscode.SemanticTokensLegend(['property','parameter','type','variable']);
  context.subscriptions.push(vscode.languages.registerDocumentSemanticTokensProvider(languageSelector, {
    provideDocumentSemanticTokens(document) {
      const index = indexDocument(document);
      const builder = new vscode.SemanticTokensBuilder(legend);
      for (const token of index.tokens) {
        const binding = index.parameters.get(token.offset);
        const kind = index.properties.has(token.offset) ? 'property' : binding ? (binding.kind ? 'variable' : 'parameter')
          : (index.primitiveTypes.has(token.offset) || index.typedNames.has(token.value)) ? 'type' : undefined;
        if (kind && !token.value.includes('\n')) {
          const start = document.positionAt(token.offset);
          builder.push(start.line, start.character, token.value.length, legend.tokenTypes.indexOf(kind), 0);
        }
      }
      return builder.build();
    }
  }, legend));
  const diagnostics = vscode.languages.createDiagnosticCollection('kyna');
  const inspectionOutput = vscode.window.createOutputChannel('Kyna Compiler');
  const documentCommands = createDocumentCommands(inspectionOutput);
  context.subscriptions.push(documentCommands);
  const { formattingProvider, runActive, inspectActive } = documentCommands;
  const runButton = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
  runButton.text = '$(play) Run Kyna';
  runButton.command = 'kyna.run';
  const projectStatus = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 99);
  projectStatus.command = 'kyna.openManifest';
  const projectProvider = new KynaProjectProvider();
  const routesProvider = new KynaRoutesProvider();
  const manifestWatcher = vscode.workspace.createFileSystemWatcher('**/kyna.toml');
  const routesWatcher = vscode.workspace.createFileSystemWatcher('**/src/routes/**/*.kyna');

  function updateStopButton(root, ended) {
    const running = Boolean(root && projectRuns(root).some(execution => execution !== ended));
    vscode.commands.executeCommand('setContext', 'kyna.projectRunning', running);
  }
  const activeRoot = () => {
    const document = vscode.window.activeTextEditor?.document;
    return document && findProjectRoot(document.fileName);
  };
  const updateButton = editor => {
    if (editor && editor.document.languageId === 'kyna') runButton.show();
    else runButton.hide();
    const root = editor ? findProjectRoot(editor.document.fileName) : undefined;
    updateStopButton(root);
    runButton.tooltip = root ? 'Run the Kyna project' : 'Run the active Kyna file';
    vscode.commands.executeCommand('setContext', 'kyna.inProject', Boolean(root));
    if (root) {
      try {
        const source = fs.readFileSync(path.join(root, 'kyna.toml'), 'utf8');
        const name = source.match(/^name\s*=\s*"([^"]+)"/m)?.[1] || path.basename(root);
        const template = source.match(/^template\s*=\s*"([^"]+)"/m)?.[1] || 'custom';
        projectStatus.text = `$(package) ${name}`;
        projectStatus.tooltip = `Kyna ${template} project · Open kyna.toml`;
        projectStatus.show();
      } catch (_) { projectStatus.hide(); }
    } else projectStatus.hide();
  };

  const refreshManifest = () => {
    updateButton(vscode.window.activeTextEditor);
    projectProvider.refresh();
    routesProvider.refresh();
  };

  context.subscriptions.push(
    diagnostics,
    compilerTypes,
    inspectionOutput,
    runButton,
    projectStatus,
    manifestWatcher,
    routesWatcher,
    vscode.window.registerTreeDataProvider('kyna.project', projectProvider),
    vscode.window.registerTreeDataProvider('kyna.routes', routesProvider),
    vscode.window.registerFileDecorationProvider(projectDecorations),
    vscode.commands.registerCommand('kyna.run', resource => {
      const uri = resource || vscode.window.activeTextEditor?.document.uri;
      if (uri && findProjectRoot(uri.fsPath)) return runProjectTask('run', uri);
      return runActive('run');
    }),
    vscode.commands.registerCommand('kyna.runFile', () => runActive('run')),
    vscode.commands.registerCommand('kyna.checkFile', () => runActive('check')),
    vscode.commands.registerCommand('kyna.showTokens', () => inspectActive('tokens', 'Tokens')),
    vscode.commands.registerCommand('kyna.showAst', () => inspectActive('ast', 'Syntax tree')),
    vscode.commands.registerCommand('kyna.showHir', () => inspectActive('hir', 'HIR')),
    vscode.commands.registerCommand('kyna.showMir', () => inspectActive('mir', 'MIR')),
    vscode.commands.registerCommand('kyna.showBytecode', () => inspectActive('inspect', 'Source bytes')),
    vscode.commands.registerCommand('kyna.stopProject', stopProject),
    vscode.commands.registerCommand('kyna.generateIcons', generateIcons),
    vscode.commands.registerCommand('kyna.applyTerminalColors', async () => {
      if (!vscode.workspace.workspaceFolders?.length) return;
      const config = vscode.workspace.getConfiguration('workbench');
      const existing = config.inspect('colorCustomizations')?.workspaceValue || {};
      await config.update('colorCustomizations', {...existing, ...{"terminal.ansiGreen": "#51b682", "terminal.ansiBlue": "#619ae3", "terminal.ansiMagenta": "#ad85d9", "terminal.ansiCyan": "#58b9bc", "terminal.ansiYellow": "#dba665", "terminal.ansiRed": "#df7688"}}, vscode.ConfigurationTarget.Workspace);
    }),
    vscode.commands.registerCommand('kyna.runProject', resource => runProjectTask('run', resource)),
    vscode.commands.registerCommand('kyna.devProject', resource => runProjectTask('dev', resource)),
    vscode.commands.registerCommand('kyna.installDependencies', resource => runProjectTask('install', resource)),
    vscode.commands.registerCommand('kyna.generateRoute', resource => generateRoute(resource).then(() => {
      projectProvider.refresh(); routesProvider.refresh();
    })),
    vscode.commands.registerCommand('kyna.configureProject', resource => configureProject(resource).then(() => projectProvider.refresh())),
    vscode.commands.registerCommand('kyna.openManifest', resource => openManifest(resource)),
    vscode.commands.registerCommand('kyna.openProjectFile', (file, line) => openProjectFile(file, line)),
    vscode.commands.registerCommand('kyna.createProjectFolders', async item => {
      const root = item?.root || await resolveProjectRoot();
      if (!root) return;
      for (const folder of Object.keys(require('./src/project-roles').roles))
        await vscode.workspace.fs.createDirectory(vscode.Uri.file(path.join(root, 'src', folder)));
      projectProvider.refresh();
    }),
    vscode.commands.registerCommand('kyna.openRequest', openRequest),
    vscode.commands.registerCommand('kyna.openRoute', openRouteHandler),
    vscode.commands.registerCommand('kyna.openRouteEndpoint', route => openRouteEndpoint(route?.route || route)),
    vscode.commands.registerCommand('kyna.openRoutesFolder', async resource => {
      const root = await resolveProjectRoot(resource);
      if (root) await vscode.commands.executeCommand(
        'revealInExplorer', vscode.Uri.file(path.join(root, 'src', 'routes')));
    }),
    vscode.commands.registerCommand('kyna.refreshRoutes', () => routesProvider.refresh()),
    vscode.languages.registerCompletionItemProvider(languageSelector, completionProvider, '.', '"', '/', '(', '{', ','),
    vscode.languages.registerCompletionItemProvider(manifestSelector, manifestCompletionProvider, '[', '=', ' '),
    vscode.languages.registerSignatureHelpProvider(languageSelector, signatureProvider, '(', ','),
    vscode.languages.registerOnTypeFormattingEditProvider(languageSelector, {
      provideOnTypeFormattingEdits(document, position) {
        if (!position.line) return [];
        const previous = document.lineAt(position.line - 1);
        const before = document.getText(new vscode.Range(new vscode.Position(0, 0), previous.range.end));
        if (!needsSemicolon(before, document.lineAt(position.line).text)) return [];
        return [vscode.TextEdit.insert(new vscode.Position(position.line - 1, previous.text.trimEnd().length), ';')];
      }
    }, '\n'),
    vscode.languages.registerDefinitionProvider(languageSelector, definitionProvider),
    vscode.languages.registerHoverProvider(languageSelector, hoverProvider),
    vscode.languages.registerDocumentSymbolProvider(languageSelector, symbolProvider),
    vscode.languages.registerCodeLensProvider(languageSelector, codeLensProvider),
    vscode.languages.registerCodeLensProvider(manifestSelector, manifestCodeLensProvider),
    vscode.languages.registerDocumentFormattingEditProvider(languageSelector, formattingProvider),
    vscode.workspace.onDidOpenTextDocument(document => scheduleValidation(document, diagnostics)),
    vscode.workspace.onDidChangeTextDocument(event => {
      if (['kyna', 'kyna-manifest'].includes(event.document.languageId)) compilerTypes.invalidate();
      scheduleValidation(event.document, diagnostics);
      for (const document of vscode.workspace.textDocuments)
        if (document !== event.document) scheduleValidation(document, diagnostics);
    }),
    vscode.workspace.onDidSaveTextDocument(document => {
      validate(document, diagnostics);
      for (const dependent of vscode.workspace.textDocuments)
        if (dependent !== document) scheduleValidation(dependent, diagnostics);
      if (path.basename(document.fileName) === 'kyna.toml') projectProvider.refresh();
      if (document.fileName.includes(`${path.sep}src${path.sep}routes${path.sep}`)) {
        routesProvider.refresh(); projectProvider.refresh();
      }
    }),
    vscode.workspace.onDidCloseTextDocument(document => {
      if (document.languageId === 'kyna') compilerTypes.invalidate();
      closeDocument(document, diagnostics);
    }),
    vscode.window.onDidChangeActiveTextEditor(editor => {
      updateButton(editor);
      routesProvider.refresh();
      projectProvider.refresh();
      if (editor) scheduleValidation(editor.document, diagnostics);
    }),
    vscode.tasks.onDidStartTask(() => updateStopButton(activeRoot())),
    vscode.tasks.onDidEndTask(event => updateStopButton(activeRoot(), event.execution)),
    manifestWatcher.onDidCreate(refreshManifest),
    manifestWatcher.onDidChange(refreshManifest),
    manifestWatcher.onDidDelete(refreshManifest),
    routesWatcher.onDidCreate(() => { routesProvider.refresh(); projectProvider.refresh(); }),
    routesWatcher.onDidChange(() => { routesProvider.refresh(); projectProvider.refresh(); }),
    routesWatcher.onDidDelete(() => { routesProvider.refresh(); projectProvider.refresh(); })
  );
  const sourceWatcher = vscode.workspace.createFileSystemWatcher('**/*.{ky,kyna,kyna.d,ky.d,d.ky}');
  const reloadTypes = () => { compilerTypes.invalidate(); dependencyChanged(diagnostics); };
  context.subscriptions.push(sourceWatcher,
    vscode.workspace.onDidChangeConfiguration(event => {
      if (event.affectsConfiguration('kyna.executable')) reloadTypes();
    }),
    sourceWatcher.onDidCreate(reloadTypes),
    sourceWatcher.onDidChange(reloadTypes),
    sourceWatcher.onDidDelete(reloadTypes));
  vscode.workspace.textDocuments.forEach(document => scheduleValidation(document, diagnostics));
  updateButton(vscode.window.activeTextEditor);
}

function deactivate() {
  disposeValidation();
}

module.exports = { activate, deactivate };
