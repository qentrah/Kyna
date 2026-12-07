// Locate the configured or workspace Kyna executable.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');
function executable(document) {
  const configured = vscode.workspace.getConfiguration('kyna').get('executable', '');
  if (configured) return configured;
  const folder = document ? vscode.workspace.getWorkspaceFolder(document.uri) : undefined;
  const candidates = [];
  const executableNames = process.platform === 'win32'
    ? ['ky.exe', 'kyna.exe']
    : ['ky', 'kyna'];
  const addLocalBuilds = directory => {
    for (const profile of ['debug', 'release'])
      for (const name of executableNames)
        candidates.push(path.join(directory, 'target', profile, name));
  };
  if (folder) addLocalBuilds(folder.uri.fsPath);
  if (document) {
    let directory = path.dirname(document.fileName);
    for (;;) {
      addLocalBuilds(directory);
      const parent = path.dirname(directory);
      if (parent === directory) break;
      directory = parent;
    }
  }
  const local = candidates.find(candidate => fs.existsSync(candidate));
  if (local) return local;
  // A window opened from the Dock may not inherit the user's shell PATH.
  const directories = (process.env.PATH || '').split(path.delimiter).filter(Boolean);
  directories.push(path.join(require('os').homedir(), '.local', 'bin'));
  for (const directory of directories) {
    for (const name of executableNames) {
      const candidate = path.join(directory, name);
      try { fs.accessSync(candidate, fs.constants.X_OK); return candidate; } catch { /* Try next. */ }
    }
  }
  return 'ky';
}


module.exports = { executable };
