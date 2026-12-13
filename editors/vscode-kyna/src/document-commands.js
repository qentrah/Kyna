// Owns formatting and active-document execution/inspection commands.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');
const childProcess = require('child_process');
const { findProjectRoot } = require('./project-context');
const { executable } = require('./cli');
function createDocumentCommands(inspectionOutput, runner = childProcess) {
let inspection;
let inspectionGeneration = 0;
function formatDocument(document, token) {
  if (token.isCancellationRequested) return Promise.resolve([]);
  return new Promise((resolve, reject) => {
    const process = runner.spawn(executable(document),
      ['fmt', '-', '--no-color', '--no-interactive'],
      { cwd: path.dirname(document.fileName), stdio: ['pipe', 'pipe', 'pipe'] });
    let stdout = '';
    let stderr = '';
    process.stdout.setEncoding('utf8');
    process.stderr.setEncoding('utf8');
    process.stdout.on('data', chunk => { stdout += chunk; });
    process.stderr.on('data', chunk => { stderr += chunk; });
    const cancellation = token.onCancellationRequested(() => process.kill());
    process.on('error', error => { cancellation.dispose(); reject(error); });
    process.stdin.on('error', error => {
      cancellation.dispose();
      process.kill();
      if (token.isCancellationRequested) resolve([]);
      else reject(error);
    });
    process.on('close', code => {
      cancellation.dispose();
      if (token.isCancellationRequested) return resolve([]);
      if (code !== 0) return reject(new Error(stderr.trim() || `ky fmt exited with ${code}`));
      const fullDocument = new vscode.Range(
        new vscode.Position(0, 0),
        document.positionAt(document.getText().length)
      );
      resolve(stdout === document.getText() ? [] : [vscode.TextEdit.replace(fullDocument, stdout)]);
    });
    process.stdin.end(document.getText());
  });
}

const formattingProvider = {
  async provideDocumentFormattingEdits(document, _options, token) {
    try {
      return await formatDocument(document, token);
    } catch (error) {
      vscode.window.showErrorMessage(`Kyna formatting failed: ${error.message}. Set kyna.executable if ky is not on PATH.`);
      return [];
    }
  }
};

async function runActive(command) {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== 'kyna') return;
  if (!await editor.document.save()) {
    vscode.window.showErrorMessage(`Kyna ${command} stopped because the active file could not be saved.`);
    return;
  }
  const program = executable(editor.document);
  const arguments = [command, editor.document.fileName, '--color', 'always'];
  const name = command === 'run' ? 'Kyna Run' : 'Kyna Check';
  for (const execution of vscode.tasks.taskExecutions) {
    const definition = execution.task.definition;
    if (definition.type === 'kyna' && definition.file === editor.document.fileName && definition.command === command)
      execution.terminate();
  }
  const folder = vscode.workspace.getWorkspaceFolder(editor.document.uri);
  const task = new vscode.Task(
    { type: 'kyna', command, file: editor.document.fileName, project: findProjectRoot(editor.document.fileName) },
    folder || vscode.TaskScope.Workspace,
    name,
    'Kyna',
    new vscode.ProcessExecution(program, arguments, {
      cwd: path.dirname(editor.document.fileName)
    }),
    ['$kyna']
  );
  task.presentationOptions = {
    echo: false,
    reveal: vscode.TaskRevealKind.Always,
    panel: vscode.TaskPanelKind.Dedicated,
    clear: true,
    focus: true,
    showReuseMessage: false
  };
  await vscode.tasks.executeTask(task);
}

async function inspectActive(command, title) {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== 'kyna') return;
  const generation = ++inspectionGeneration;
  if (inspection) inspection.kill();
  if (!await editor.document.save()) {
    vscode.window.showErrorMessage(`Kyna ${command} stopped because the active file could not be saved.`);
    return;
  }
  if (generation !== inspectionGeneration) return;
  const document = editor.document;
  inspection = runner.execFile(executable(document),
    [command, document.fileName, '--no-color'],
    { cwd: path.dirname(document.fileName), maxBuffer: 8 * 1024 * 1024 },
    (error, stdout, stderr) => {
      if (generation !== inspectionGeneration) return;
      inspection = undefined;
      inspectionOutput.clear();
      inspectionOutput.appendLine(`${title}: ${document.fileName}`);
      inspectionOutput.append(stdout);
      inspectionOutput.append(stderr);
      if (error && !stdout && !stderr) inspectionOutput.appendLine(error.message);
      inspectionOutput.show(true);
    });
}


return { formattingProvider, runActive, inspectActive,
  dispose() { ++inspectionGeneration; if (inspection) inspection.kill(); } };
}
module.exports = { createDocumentCommands };
