const { randomBytes } = require('node:crypto');

async function sendRequest(origin, method, input) {
  const url = new URL(input.path, origin);
  if (url.origin !== origin || !input.path.startsWith('/'))
    throw new Error('Enter a path on the project server.');
  const headers = new Headers();
  for (const line of input.headers.split(/\r?\n/).filter(line => line.trim())) {
    const separator = line.indexOf(':');
    if (separator <= 0) throw new Error('Use one Name: value header per line.');
    headers.append(line.slice(0, separator).trim(), line.slice(separator + 1).trim());
  }
  if (input.token) {
    if (headers.has('authorization')) throw new Error('Use the bearer field or an Authorization header, once.');
    headers.set('Authorization', 'Bearer ' + input.token);
  }
  const body = ['GET', 'HEAD'].includes(method) ? undefined : input.body || undefined;
  const response = await fetch(url, { method, headers, body, redirect: 'manual', signal: AbortSignal.timeout(30000) });
  const chunks = [];
  let size = 0;
  for await (const chunk of response.body || []) {
    size += chunk.length;
    if (size > 2 * 1024 * 1024) throw new Error('Response exceeds the 2 MB preview limit.');
    chunks.push(chunk);
  }
  let text = Buffer.concat(chunks).toString('utf8');
  let isJson = false;
  try { text = JSON.stringify(JSON.parse(text), null, 2); isJson = true; } catch { /* Display plain text verbatim. */ }
  return { isJson, statusCode: response.status, status: [response.status, response.statusText].join(' ').trim(),
    headers: Array.from(response.headers, ([key, value]) => key + ': ' + value).join('\n'), body: text };
}

// Runs inside the webview. Keep response content in text nodes.
function renderResponse(element, text, format) {
  element.textContent = '';
  if (!format || text.length > 100000) {
    element.textContent = text;
    return;
  }
  const fragment = document.createDocumentFragment();
  const tokens = format === 'headers' ? /^[^:\n]+(?=:)/gm
    : /"(?:\\.|[^"\\])*"|true|false|null|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;
  let end = 0;
  for (const match of text.matchAll(tokens)) {
    fragment.append(text.slice(end, match.index));
    const span = document.createElement('span');
    const token = match[0];
    end = match.index + token.length;
    if (format === 'headers' || text[end] === ':') span.className = 'key';
    else if (token.startsWith('"')) span.className = 'string';
    else span.className = /^[-\d]/.test(token) ? 'number' : 'literal';
    span.textContent = token;
    fragment.append(span);
  }
  fragment.append(text.slice(end));
  element.append(fragment);
}

function openTester(vscode, route, origin) {
  const method = route.method.toUpperCase();
  const nonce = randomBytes(16).toString('hex');
  const panel = vscode.window.createWebviewPanel('kyna.routeTester', method + ' ' + route.path,
    vscode.ViewColumn.Active, { enableScripts: true, localResourceRoots: [] });
  let busy = false;
  panel.webview.onDidReceiveMessage(async input => {
    if (input.ready) return panel.webview.postMessage({ method, path: route.path, origin });
    if (busy || typeof input.path !== 'string' || typeof input.headers !== 'string' || typeof input.body !== 'string') return;
    busy = true;
    try { await panel.webview.postMessage(await sendRequest(origin, method, input)); }
    catch (error) { await panel.webview.postMessage({ error: error.cause?.message || error.message }); }
    finally { busy = false; }
  });
  panel.webview.html = `<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}'">
<style nonce="${nonce}">
body{max-width:54rem;margin:2rem auto;padding:0 1.25rem;color:var(--vscode-foreground);font-family:var(--vscode-font-family)}
form{display:grid;gap:1rem}label{display:grid;gap:.4rem}input,textarea,pre{font:var(--vscode-editor-font-size) var(--vscode-editor-font-family)}
input,textarea{padding:.6rem;background:var(--vscode-input-background);color:var(--vscode-input-foreground);border:1px solid var(--vscode-input-border,gray)}
button{justify-self:start;padding:.5rem 1rem;color:var(--vscode-button-foreground);background:var(--vscode-button-background);border:0;cursor:pointer}
pre{white-space:pre-wrap;overflow-wrap:anywhere}textarea{resize:vertical}[hidden]{display:none}
#output:not(:empty),#outHeaders:not(:empty){padding:.85rem 1rem;line-height:1.55;background:var(--vscode-textCodeBlock-background);border:1px solid var(--vscode-panel-border);border-radius:4px}
.key{color:var(--vscode-symbolIcon-propertyForeground,var(--vscode-textLink-foreground))}
.string{color:var(--vscode-debugTokenExpression-string,var(--vscode-foreground))}
.number{color:var(--vscode-debugTokenExpression-number,var(--vscode-foreground))}
.literal{color:var(--vscode-debugTokenExpression-boolean,var(--vscode-foreground))}
#status{font-weight:600}#status.success{color:var(--vscode-testing-iconPassed)}#status.redirect{color:var(--vscode-editorWarning-foreground)}#status.error{color:var(--vscode-errorForeground)}
summary{cursor:pointer}
</style></head><body><h1>Route tester</h1><p id="address"></p><form>
<label>Path and query<input id="path" required></label>
<label>Bearer token (optional)<input id="token" type="password" autocomplete="off" spellcheck="false"></label>
<label>Request headers<textarea id="headers" rows="3" placeholder="Accept: application/json"></textarea></label>
<label id="bodyLabel">Request body<textarea id="body" rows="6"></textarea></label>
<button id="send" disabled>Send request</button></form>
<h2>Response</h2><p role="status" id="status"></p><details><summary>Response headers</summary><pre id="outHeaders"></pre></details><pre id="output"></pre>
<script nonce="${nonce}">
${renderResponse.toString()}
const api=acquireVsCodeApi(), el=id=>document.getElementById(id);
window.addEventListener('message',({data})=>{
  if(data.method){el('address').textContent=data.method+' '+data.origin;el('path').value=data.path;
    el('bodyLabel').hidden=['GET','HEAD'].includes(data.method);el('send').disabled=false;return;}
  el('send').disabled=false;el('status').textContent=data.error||data.status;
  el('status').className=data.error||data.statusCode>=400?'error':data.statusCode>=300?'redirect':'success';
  renderResponse(el('outHeaders'),data.headers||'','headers');
  renderResponse(el('output'),data.body||'',data.isJson?'json':'');
});
document.querySelector('form').onsubmit=e=>{e.preventDefault();el('send').disabled=true;el('status').className='';el('status').textContent='Sending…';
  api.postMessage({path:el('path').value,headers:el('headers').value,token:el('token').value,body:el('body').value});};
api.postMessage({ready:true});
</script></body></html>`;
}
module.exports = { openTester, sendRequest };
