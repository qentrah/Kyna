const { projectShells, observeProjectShells } = require('./src/project-shells');
// Owns extension activation and subscriptions.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');

const { needsSemicolon } = require('./src/statement-ending');
const languageSelector = { language: 'kyna', scheme: 'file' };
const manifestSelector = { language: 'kyna-manifest', scheme: 'file' };
const { executable } = require('./src/cli');
const { compilerTypes } = require('./src/compiler-types');
const { createDiagnostics } = require('./src/diagnostics');
const { validate, scheduleValidation, closeDocument, disposeValidation, dependencyChanged } = createDiagnostics(executable);
const { createDocumentCommands } = require('./src/document-commands');
const { initializeProjectSelection, rememberProject, findProjectRoot, resolveProjectRoot } = require('./src/project-context');
const { runProjectTask, openManifest, openProjectFile, openRouteEndpoint, readServerAddress, generateRoute, configureProject } = require('./src/project-commands');
const { KynaProjectProvider, KynaRoutesProvider, projectDecorations } = require('./src/project-views');
const { signatureProvider, completionProvider, definitionProvider, hoverProvider, symbolProvider, manifestCompletionProvider } = require('./src/language-features');

function activate(context) {
  initializeProjectSelection(context.workspaceState);
  const diagnostics = vscode.languages.createDiagnosticCollection('kyna');
  const inspectionOutput = vscode.window.createOutputChannel('Kyna Compiler');
  const documentCommands = createDocumentCommands(inspectionOutput);
  context.subscriptions.push(documentCommands);
  const { formattingProvider, runActive, inspectActive } = documentCommands;
  const runButton = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
  runButton.text = '$(play) Run Kyna';
  runButton.command = 'kyna.runFile';
  runButton.tooltip = 'Run the active Kyna file';
  const projectStatus = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 99);
  projectStatus.command = 'kyna.openManifest';
  const projectProvider = new KynaProjectProvider();
  const routesProvider = new KynaRoutesProvider();
  const manifestWatcher = vscode.workspace.createFileSystemWatcher('**/kyna.toml');
  const routesWatcher = vscode.workspace.createFileSystemWatcher('**/src/routes/**/*.kyna');

  const updateButton = editor => {
    if (editor && editor.document.languageId === 'kyna') runButton.show();
    else runButton.hide();
    const root = editor ? findProjectRoot(editor.document.fileName) : undefined;
    vscode.commands.executeCommand('setContext', 'kyna.inProject', Boolean(root));
    const active = !!root && (projectShells.has(root) || vscode.tasks.taskExecutions.some(e =>
      e.task.definition.project === root && ['run', 'dev'].includes(e.task.definition.command)));
    vscode.commands.executeCommand('setContext', 'kyna.projectActive', active);
    runButton.color = new vscode.ThemeColor(active ? 'disabledForeground' : 'testing.iconPassed');
    runButton.command = root ? 'kyna.runProject' : 'kyna.runFile';
    runButton.tooltip = root ? 'Run or restart the project entry point' : 'Run the active Kyna file';
    if (root) {
      const task = vscode.tasks.taskExecutions.find(e => e.task.definition.project === root &&
        ['run', 'dev'].includes(e.task.definition.command));
      runButton.text = task ? (task.task.definition.command === 'dev' ? '$(eye) Watching' : '$(terminal) Project task active') : '$(play) Run Kyna';
      rememberProject(root);
      try {
        const source = fs.readFileSync(path.join(root, 'kyna.toml'), 'utf8');
        const name = source.match(/^name\s*=\s*"([^"]+)"/m)?.[1] || path.basename(root);
        const template = source.match(/^template\s*=\s*"([^"]+)"/m)?.[1] || 'custom';
        projectStatus.text = `$(package) ${name}`;
        projectStatus.tooltip = `Kyna ${template} project · Open kyna.toml`;
        projectStatus.show();
      } catch (_) { projectStatus.hide(); }
    } else { projectStatus.hide(); runButton.text = '$(play) Run Kyna'; }
  };

  context.subscriptions.push(
    compilerTypes,
    diagnostics,
    inspectionOutput,
    runButton,
    projectStatus,
    vscode.tasks.onDidStartTask(() => updateButton(vscode.window.activeTextEditor)),
    vscode.tasks.onDidEndTask(() => setTimeout(() => updateButton(vscode.window.activeTextEditor), 0)),
    vscode.tasks.onDidEndTaskProcess(({ execution, exitCode }) => {
      if (execution.task.definition.type !== 'kyna') return;
      if (execution.task.definition.command === 'check' && exitCode === 0)
        vscode.window.setStatusBarMessage('$(check) Kyna check passed', 5000);
      if (exitCode && ![130, 143].includes(exitCode))
        vscode.window.setStatusBarMessage('$(error) Kyna task failed · see task terminal', 10000);
    }),
    manifestWatcher,
    routesWatcher,
    vscode.window.registerTreeDataProvider('kyna.project', projectProvider),
    vscode.window.registerTreeDataProvider('kyna.routes', routesProvider),
    vscode.window.registerFileDecorationProvider(projectDecorations),
    vscode.commands.registerCommand('kyna.runFile', () => runActive('run')),
    vscode.commands.registerCommand('kyna.checkFile', () => runActive('check')),
    vscode.commands.registerCommand('kyna.showTokens', () => inspectActive('tokens', 'Tokens')),
    vscode.commands.registerCommand('kyna.showAst', () => inspectActive('ast', 'Syntax tree')),
    vscode.commands.registerCommand('kyna.showHir', () => inspectActive('hir', 'HIR')),
    vscode.commands.registerCommand('kyna.showMir', () => inspectActive('mir', 'MIR')),
    vscode.commands.registerCommand('kyna.showBytecode', () => inspectActive('inspect', 'Source bytes')),
    vscode.commands.registerCommand('kyna.restartActiveProject', resource => runProjectTask('run', resource)),
    vscode.commands.registerCommand('kyna.runProject', resource => runProjectTask('run', resource)),
    vscode.commands.registerCommand('kyna.stopProject', resource => runProjectTask('stop', resource)),
    vscode.commands.registerCommand('kyna.devProject', resource => runProjectTask('dev', resource)),
    vscode.commands.registerCommand('kyna.installDependencies', resource => runProjectTask('install', resource)),
    vscode.commands.registerCommand('kyna.generateRoute', resource => generateRoute(resource).then(() => {
      projectProvider.refresh(); routesProvider.refresh();
    })),
    vscode.commands.registerCommand('kyna.configureProject', resource => configureProject(resource).then(() => projectProvider.refresh())),
    vscode.commands.registerCommand('kyna.openManifest', resource => openManifest(resource)),
    vscode.commands.registerCommand('kyna.openProjectFile', (file, line) => openProjectFile(file, line)),
    vscode.commands.registerCommand('kyna.openApiClient', item => {
      const route = item?.route || item;
      if (!route?.registryFile) return;
      const root = path.resolve(path.dirname(route.registryFile), '../..');
      const { host, port } = readServerAddress(root);
      const address = host.includes(':') && !host.startsWith('[') ? '[' + host + ']' : host;
      require('./src/api-client').openApiClient(new URL('http://' + address + ':' + port).origin, route);
    }),
    vscode.commands.registerCommand('kyna.testRoute', item => {
      const route = item?.route || item;
      if (!route?.registryFile) return;
      const root = path.resolve(path.dirname(route.registryFile), '../..');
      const { host, port } = readServerAddress(root);
      const address = host.includes(':') && !host.startsWith('[') ? '[' + host + ']' : host;
      require('./src/route-tester').openTester(vscode, route, new URL('http://' + address + ':' + port).origin);
    }),
    vscode.commands.registerCommand('kyna.openRoute', item => openProjectFile((item?.route || item)?.file, 0)),
    vscode.commands.registerCommand('kyna.openRouteEndpoint', route => openRouteEndpoint(route)),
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
    vscode.languages.registerDocumentFormattingEditProvider(languageSelector, formattingProvider),
    vscode.workspace.onDidOpenTextDocument(document => scheduleValidation(document, diagnostics)),
    vscode.workspace.onDidChangeTextDocument(event => {
      if (['kyna', 'kyna-manifest'].includes(event.document.languageId)) compilerTypes.invalidate();
      scheduleValidation(event.document, diagnostics);
      for (const document of vscode.workspace.textDocuments)
        if (document !== event.document) scheduleValidation(document, diagnostics);
    }),
    vscode.workspace.onDidSaveTextDocument(document => {
      if (['kyna', 'kyna-manifest'].includes(document.languageId)) compilerTypes.invalidate();
      validate(document, diagnostics);
      for (const dependent of vscode.workspace.textDocuments)
        if (dependent !== document) scheduleValidation(dependent, diagnostics);
      if (path.basename(document.fileName) === 'kyna.toml') projectProvider.refresh();
      if (document.fileName.includes(`${path.sep}src${path.sep}routes${path.sep}`)) {
        routesProvider.refresh(); projectProvider.refresh();
      }
    }),
    vscode.workspace.onDidCloseTextDocument(document => {
      if (['kyna', 'kyna-manifest'].includes(document.languageId)) compilerTypes.invalidate();
      closeDocument(document, diagnostics);
    }),
    vscode.window.onDidChangeActiveTextEditor(editor => {
      updateButton(editor);
      projectProvider.refresh();
      routesProvider.refresh();
      if (editor) scheduleValidation(editor.document, diagnostics);
    }),
    manifestWatcher.onDidCreate(() => { compilerTypes.invalidate(); projectProvider.refresh(); }),
    manifestWatcher.onDidChange(() => { compilerTypes.invalidate(); projectProvider.refresh(); }),
    manifestWatcher.onDidDelete(() => { compilerTypes.invalidate(); projectProvider.refresh(); }),
    routesWatcher.onDidCreate(() => { routesProvider.refresh(); projectProvider.refresh(); }),
    routesWatcher.onDidChange(() => { routesProvider.refresh(); projectProvider.refresh(); }),
    routesWatcher.onDidDelete(() => { routesProvider.refresh(); projectProvider.refresh(); })
  );
  const reloadTypes = () => { compilerTypes.invalidate(); dependencyChanged(diagnostics); };
  const sourceWatcher = vscode.workspace.createFileSystemWatcher('**/*.{ky,kyna,kyna.d,ky.d}');
  context.subscriptions.push(sourceWatcher,
    sourceWatcher.onDidCreate(reloadTypes),
    sourceWatcher.onDidChange(reloadTypes),
    sourceWatcher.onDidDelete(reloadTypes));
  vscode.workspace.textDocuments.forEach(document => scheduleValidation(document, diagnostics));
  observeProjectShells(context, () => updateButton(vscode.window.activeTextEditor));
  updateButton(vscode.window.activeTextEditor);
}

function deactivate() {
  disposeValidation();
}

module.exports = { activate, deactivate };
