// Owns project discovery and selection.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');
function findProjectRoot(startPath) {
  let directory = startPath;
  try {
    if (fs.statSync(directory).isFile()) directory = path.dirname(directory);
  } catch (_) {
    directory = path.dirname(directory);
  }
  for (;;) {
    if (fs.existsSync(path.join(directory, 'kyna.toml'))) return directory;
    const parent = path.dirname(directory);
    if (parent === directory) return undefined;
    directory = parent;
  }
}

let selectedRoot;
let workspaceState;

function initializeProjectSelection(state) {
  workspaceState = state;
  selectedRoot = state.get('kyna.selectedRoot');
}

function rememberProject(root) {
  if (root && root !== selectedRoot) {
    selectedRoot = root;
    workspaceState?.update('kyna.selectedRoot', root);
  }
  return root;
}

async function resolveProjectRoot(resource, allowSelection = true) {
  const candidate = resource?.fsPath || vscode.window.activeTextEditor?.document.fileName;
  const direct = candidate ? findProjectRoot(candidate) : undefined;
  if (direct) return rememberProject(direct);
  if (selectedRoot && fs.existsSync(path.join(selectedRoot, 'kyna.toml'))) return selectedRoot;
  const manifests = await vscode.workspace.findFiles('**/kyna.toml', '**/{.git,node_modules,build,build-*}/**', 50);
  if (manifests.length === 0) {
    if (allowSelection)
      vscode.window.showWarningMessage('No kyna.toml project was found. Run “ky new” or “ky init” first.');
    return undefined;
  }
  if (manifests.length === 1) return path.dirname(manifests[0].fsPath);
  if (!allowSelection) return undefined;
  const selected = await vscode.window.showQuickPick(
    manifests.map(uri => ({ label: path.basename(path.dirname(uri.fsPath)), description: path.dirname(uri.fsPath), uri })),
    { placeHolder: 'Select a Kyna project' }
  );
  return selected ? rememberProject(path.dirname(selected.uri.fsPath)) : undefined;
}

function projectDocument(root) {
  const uri = vscode.Uri.file(path.join(root, 'kyna.toml'));
  return { fileName: uri.fsPath, uri };
}


module.exports = { initializeProjectSelection, rememberProject, findProjectRoot, resolveProjectRoot, projectDocument };
