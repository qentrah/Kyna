// One lazy checker query per document version. Keep syntax-only hover usable
// with older CLIs and while the current edit does not yet type check.
const path = require('path');
const { execFile } = require('child_process');
const { executable } = require('./cli');
const { addOverlay } = require('./overlays');

function query(document, signal) {
  return new Promise((resolve, reject) => {
    const args = ['check', '-', '--source-name', document.fileName, '--types', '--no-color'];
    const cleanup = addOverlay(args);
    try {
      const child = execFile(executable(document), args, {
        cwd: path.dirname(document.fileName), signal, timeout: 10000, maxBuffer: 8 * 1024 * 1024
      }, (error, stdout) => {
        cleanup();
        if (error) return reject(error);
        try {
          const data = JSON.parse(stdout);
          if (data.schema !== 'kyna.types/v1' || !Array.isArray(data.identifiers))
            throw new Error('unsupported identifier types');
          resolve(data.identifiers);
        } catch (error) { reject(error); }
      });
      child.stdin.on('error', () => {});
      child.stdin.end(document.getText());
    } catch (error) { cleanup(); reject(error); }
  });
}

// The CLI reports sorted UTF-8 byte ranges. Translate to editor UTF-16
// offsets in one pass so each subsequent lookup is a single Map read.
function indexTypes(document, items) {
  const bytes = Buffer.from(document.getText(), 'utf8');
  const index = new Map();
  let last = 0, offset = 0;
  for (const item of items) {
    if (!Number.isInteger(item.start) || item.start < last || item.start > bytes.length)
      throw new Error('invalid identifier offset');
    offset += bytes.toString('utf8', last, item.start).length;
    index.set(offset, item);
    last = item.start;
  }
  return index;
}

function createTypeLookup(load = query) {
  let versions = new WeakMap();
  const pending = new Set();
  function invalidate() {
    versions = new WeakMap();
    for (const controller of pending) controller.abort();
    pending.clear();
  }
  async function at(document, offset) {
    if (document.uri.scheme !== 'file' || document.isClosed) return;
    let entry = versions.get(document);
    if (!entry || entry.version !== document.version) {
      entry?.controller.abort();
      const controller = new AbortController();
      pending.add(controller);
      const result = load(document, controller.signal)
        .then(items => controller.signal.aborted ? undefined : indexTypes(document, items))
        .catch(() => undefined)
        .finally(() => pending.delete(controller));
      entry = { version: document.version, controller, result };
      versions.set(document, entry);
    }
    const table = await entry.result;
    if (!table || entry !== versions.get(document) || document.version !== entry.version || document.isClosed) return;
    return table.get(offset);
  }
  return { at, invalidate, dispose: invalidate };
}

module.exports = { createTypeLookup, compilerTypes: createTypeLookup() };
