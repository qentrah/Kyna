const vscode = require('vscode');
const fs = require('node:fs');
const path = require('node:path');
const { randomBytes } = require('node:crypto');

const methods = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];

function prepareRequest(base, draft) {
  if (!methods.includes(draft.method)) throw Error('Select an HTTP method.');
  if (!draft.path.startsWith('/')) throw Error('Enter a path starting with /.');
  const url = new URL(base);
  const endpoint = new URL(draft.path, base);
  if (endpoint.origin !== url.origin) throw Error('Use a path on the project server.');
  endpoint.pathname = endpoint.pathname.replace(/(^|\/):([\w]+)/g, (_, slash, key) => {
    const value = draft.params[key];
    if (typeof value !== 'string' || !value.trim()) throw Error('Enter a value for :' + key);
    return slash + encodeURIComponent(value);
  });
  for (const [key, value] of new URLSearchParams(draft.query)) endpoint.searchParams.append(key, value);
  const headers = new Headers();
  for (const line of draft.headers.split('\n').filter(line => line.trim())) {
    const index = line.indexOf(':');
    if (index < 1) throw Error('Enter each header as Name: value.');
    headers.append(line.slice(0, index).trim(), line.slice(index + 1).trim());
  }
  const options = { method: draft.method, headers, redirect: 'manual' };
  if (draft.body.trim() && !['GET', 'HEAD'].includes(draft.method)) {
    try { JSON.parse(draft.body); } catch (error) { throw Error('Invalid JSON body: ' + error.message); }
    options.body = draft.body;
    if (!headers.has('content-type')) headers.set('content-type', 'application/json');
  }
  return { endpoint, options };
}

function openApiClient(base, route) {
  const method = (route.method || 'GET').toUpperCase();
  const panel = vscode.window.createWebviewPanel('kyna.request', method + ' ' + route.path,
    vscode.ViewColumn.Active, { enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [] });
  const nonce = randomBytes(20).toString('hex');
  let pending;
  panel.onDidDispose(() => pending?.abort());
  panel.webview.onDidReceiveMessage(async message => {
    if (message.type === 'handler' && route.file) {
      await vscode.commands.executeCommand('kyna.openRoute', route);
      return;
    }
    if (message.type === 'ready') {
      await panel.webview.postMessage({ type: 'init', base, path: route.path, method, methods, handler:route.file && route.alias + '.' + route.handler });
      return;
    }
    if (message.type !== 'send' || pending) return;
    pending = new AbortController();
    const timer = setTimeout(() => pending?.abort(), 30000);
    try {
      const { endpoint, options } = prepareRequest(base, message);
      panel.title = message.method + ' ' + endpoint.pathname;
      const start = Date.now();
      const response = await fetch(endpoint, { ...options, signal: pending.signal });
      const reader = response.body?.getReader();
      const chunks = [];
      let bytes = 0;
      while (reader) {
        const { value, done } = await reader.read();
        if (done) break;
        if ((bytes += value.length) > 1024 * 1024) {
          await reader.cancel();
          throw Error('Response exceeds the 1 MiB preview limit.');
        }
        chunks.push(value);
      }
      let body = Buffer.concat(chunks).toString('utf8');
      try { body = JSON.stringify(JSON.parse(body), null, 2); } catch { /* plain text */ }
      await panel.webview.postMessage({ type: 'result', status: response.status + ' ' + response.statusText +
        ' · ' + (Date.now() - start) + ' ms', body, headers: [...response.headers].map(pair => pair.join(': ')).join('\n') });
    } catch (error) {
      await panel.webview.postMessage({ type: 'result', status: error.message });
    } finally {
      clearTimeout(timer);
      pending = undefined;
    }
  });
  panel.webview.html = fs.readFileSync(path.join(__dirname, 'api-client.html'), 'utf8').replaceAll('NONCE', nonce);
}

module.exports = { openApiClient, prepareRequest };
