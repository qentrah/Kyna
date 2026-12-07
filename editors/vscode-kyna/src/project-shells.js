// Track foreground shell commands by execution identity and nearest manifest.
const vscode = require('vscode');
const { findProjectRoot } = require('./project-context');
const projectShells = new Map();
function observeProjectShells(context, refresh) {
  if (!vscode.window.onDidStartTerminalShellExecution) return;
  context.subscriptions.push(vscode.window.onDidStartTerminalShellExecution(({ terminal, execution }) => {
    const cwd = execution.cwd || terminal.shellIntegration?.cwd;
    const command = execution.commandLine.value.trim();
    if (!cwd || !/^(?:(?:\S*\/)?ky\s+(?:dev|serve|run)(?:\s+[\w./-]+)*|npm (?:start|run dev)|python3 scripts\/run\.py(?: --watch)?)$/.test(command)) return;
    const root = findProjectRoot(cwd.fsPath);
    if (!root) return;
    if (command.startsWith('npm ') &&
        vscode.workspace.getConfiguration('kyna', vscode.Uri.file(root)).get('useNpmScripts') !== true) return;
    const entries = projectShells.get(root) || new Map();
    const ended = Promise.withResolvers();
    entries.set(execution, { terminal, ended });
    projectShells.set(root, entries);
    refresh();
  }), vscode.window.onDidEndTerminalShellExecution(({ execution }) => {
    for (const [root, entries] of projectShells) {
      const item = entries.get(execution);
      if (!item) continue;
      item.ended.resolve();
      entries.delete(execution);
      if (!entries.size) projectShells.delete(root);
      refresh();
    }
  }));
}
async function stopProjectShells(root) {
  const entries = [...(projectShells.get(root)?.values() || [])];
  await Promise.all(entries.map(async ({ terminal, ended }) => {
    terminal.sendText('\x03', false);
    let timer;
    try {
      await Promise.race([ended.promise, new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error('The project terminal is still stopping. Check its output before running again.')), 10000);
      })]);
    } finally { clearTimeout(timer); }
  }));
  return entries.length > 0;
}
module.exports = { observeProjectShells, projectShells, stopProjectShells };
