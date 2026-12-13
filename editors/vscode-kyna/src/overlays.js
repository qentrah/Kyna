// The checker and the hover query must see the same unsaved dependencies.
const vscode = require('vscode');
const fs = require('fs');
const os = require('os');
const path = require('path');

function addOverlay(args) {
  const dirty = vscode.workspace.textDocuments.filter(item =>
    item.languageId === 'kyna' && item.isDirty && item.uri.scheme === 'file');
  if (!dirty.length) return () => {};
  const contents = dirty.map(item =>
    `[[source]]\npath = ${JSON.stringify(item.fileName)}\ncontent = ${JSON.stringify(item.getText())}\n`
  ).join('\n');
  if (Buffer.byteLength(contents) > 8 * 1024 * 1024) throw new Error('unsaved source exceeds the 8 MiB overlay limit');
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'kyna-overlay-'));
  const cleanup = () => fs.rmSync(directory, { recursive: true, force: true });
  try {
    const overlay = path.join(directory, 'sources.toml');
    fs.writeFileSync(overlay, contents, { mode: 0o600 });
    args.push('--source-overlay', overlay);
    return cleanup;
  } catch (error) {
    cleanup();
    throw error;
  }
}

module.exports = { addOverlay };
