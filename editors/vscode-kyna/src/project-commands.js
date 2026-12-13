// Owns project execution, route generation, and configuration commands.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');
const childProcess = require('node:child_process');
const { executable } = require('./cli');
const { findProjectRoot, resolveProjectRoot, projectDocument } = require('./project-context');
function projectRuns(root) {
  return vscode.tasks.taskExecutions.filter(({task}) => task.definition.type === 'kyna'
    && task.definition.project === root && ['run', 'dev'].includes(task.definition.command));
}

async function stopProject(resource) {
  const root = await resolveProjectRoot(resource);
  if (root) for (const execution of projectRuns(root)) execution.terminate();
}

async function generateIcons(resource) {
  const root = await resolveProjectRoot(resource);
  if (!root) return;
  const scope = vscode.workspace.getWorkspaceFolder(vscode.Uri.file(root));
  if (!scope) return vscode.window.showWarningMessage('Open the project as a workspace to apply Kyna icons.');
  await vscode.workspace.getConfiguration('workbench').update('iconTheme', 'kyna-project',
    vscode.ConfigurationTarget.Workspace);
}

async function runProjectTask(command, resource) {
  const root = await resolveProjectRoot(resource);
  if (!root) return;
  if (!await vscode.workspace.saveAll(false)) return;
  const labels = {
    run: 'Kyna Project · Run',
    dev: 'Kyna Project · Watch & Restart',
    install: 'Kyna Project · Install Dependencies'
  };
  const name = labels[command] || `Kyna ${command}`;
  if (command !== 'install') for (const execution of projectRuns(root)) execution.terminate();
  const folder = vscode.workspace.getWorkspaceFolder(vscode.Uri.file(root));
  const task = new vscode.Task(
    { type: 'kyna', command, project: root },
    folder || vscode.TaskScope.Workspace,
    name,
    'Kyna',
    new vscode.ProcessExecution(executable(projectDocument(root)),
      command === 'run' ? [command, '--color', 'always'] : [command], { cwd: root }),
    ['$kyna']
  );
  task.presentationOptions = {
    echo: false,
    reveal: vscode.TaskRevealKind.Always,
    panel: vscode.TaskPanelKind.Dedicated,
    clear: command !== 'dev',
    focus: true,
    showReuseMessage: false
  };
  await vscode.tasks.executeTask(task);
}

async function openManifest(resource) {
  const root = await resolveProjectRoot(resource);
  if (!root) return;
  await vscode.window.showTextDocument(vscode.Uri.file(path.join(root, 'kyna.toml')));
}

async function openProjectFile(fileName, line = 0) {
  if (!fileName) return;
  const document = await vscode.workspace.openTextDocument(vscode.Uri.file(fileName));
  const position = new vscode.Position(Math.max(0, Math.min(line, document.lineCount - 1)), 0);
  await vscode.window.showTextDocument(document, { selection: new vscode.Range(position, position) });
}

async function openRouteHandler(item) {
  const route = item?.route || item;
  if (!route?.file) return;
  const document = await vscode.workspace.openTextDocument(vscode.Uri.file(route.file));
  const pattern = new RegExp('\\b(?:fn|func)\\s+' + route.handler + '\\s*\\(');
  const offset = document.getText().search(pattern);
  const position = document.positionAt(Math.max(0, offset));
  await vscode.window.showTextDocument(document, {selection:new vscode.Range(position, position)});
}

function readServerAddress(root) {
  let source = '';
  try { source = fs.readFileSync(path.join(root, 'kyna.toml'), 'utf8'); } catch (_) { /* defaults */ }
  const configuredHost = source.match(/^host\s*=\s*"([^"]+)"/m)?.[1] || '127.0.0.1';
  const host = configuredHost === '0.0.0.0' || configuredHost === '::' ? '127.0.0.1' : configuredHost;
  const port = source.match(/^port\s*=\s*(\d+)/m)?.[1] || '3000';
  return { host, port };
}

async function openRequest(resource) {
  const route = resource?.route || (resource?.registryFile ? resource : { path: '/' });
  const root = route.registryFile ? path.resolve(path.dirname(route.registryFile), '../..')
    : await resolveProjectRoot(resource?.root ? vscode.Uri.file(resource.root) : resource);
  if (!root) return;
  const { host, port } = readServerAddress(root);
  require('./api-client').openApiClient(`http://${host.includes(':') && !host.startsWith('[') ? '[' + host + ']' : host}:${port}`, route);
}

async function openRouteEndpoint(routeOrResource) {
  const route = routeOrResource?.path ? routeOrResource : { path: '/' };
  const root = route.registryFile
    ? path.dirname(path.dirname(path.dirname(route.registryFile)))
    : await resolveProjectRoot(routeOrResource);
  if (!root) return;
  let endpointPath = route.path || '/';
  for (const parameter of route.parameters || []) {
    const value = await vscode.window.showInputBox({
      title: `Open ${route.method?.toUpperCase() || 'GET'} ${route.path}`,
      prompt: `Value for :${parameter}`,
      placeHolder: parameter
    });
    if (value === undefined) return;
    endpointPath = endpointPath.replace(`:${parameter}`, encodeURIComponent(value));
  }
  const { host, port } = readServerAddress(root);
  await vscode.commands.executeCommand('simpleBrowser.show', `http://${host}:${port}${endpointPath}`);
}

function validateRoutePath(value) {
  if (!value.startsWith('/')) return 'The URL path must begin with /.';
  if (/[?#\s"]/.test(value)) return 'Do not include a query, fragment, whitespace, or quote.';
  const parameters = new Set();
  for (const segment of value.slice(1).split('/')) {
    if (!segment) return value === '/' ? undefined : 'The path cannot contain empty segments.';
    if (segment.startsWith(':')) {
      const parameter = segment.slice(1);
      if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(parameter))
        return 'Route parameters must look like :userId.';
      if (parameters.has(parameter)) return `Duplicate route parameter :${parameter}.`;
      parameters.add(parameter);
    } else if (!/^[A-Za-z0-9._~-]+$/.test(segment)) {
      return `Unsupported characters in “${segment}”.`;
    }
  }
  return undefined;
}

async function generateRoute(resource) {
  const root = await resolveProjectRoot(resource);
  if (!root) return;
  const methodChoice = await vscode.window.showQuickPick(
    [
      { label: 'GET', description: 'Read a resource' },
      { label: 'POST', description: 'Create a resource' },
      { label: 'PUT', description: 'Replace a resource' },
      { label: 'PATCH', description: 'Update part of a resource' },
      { label: 'DELETE', description: 'Delete a resource' }
    ],
    { title: 'Generate Kyna Route', placeHolder: 'Select the HTTP method' }
  );
  if (!methodChoice) return;
  const method = methodChoice.label;
  const name = await vscode.window.showInputBox({
    title: 'Generate Kyna Route',
    prompt: 'Module name (creates src/routes/<name>.kyna)',
    placeHolder: 'users',
    validateInput: value => /^[A-Za-z0-9_-]+$/.test(value)
      ? undefined : 'Use letters, numbers, hyphens, or underscores.'
  });
  if (!name) return;
  const shape = await vscode.window.showQuickPick([
    { label: '/', description: 'Homepage / root route' },
    { label: `/${name}`, description: 'Static collection route' },
    { label: `/${name}/:id`, description: 'One named path parameter' },
    { label: `/${name}/:parentId/items/:itemId`, description: 'Nested route with multiple parameters' },
    { label: 'Custom path…', description: 'Enter any static or :parameter segment layout' }
  ], { title: 'Route Path', placeHolder: 'Choose a scalable route shape' });
  if (!shape) return;
  const routePath = await vscode.window.showInputBox({
    title: `${method} Route Path`,
    prompt: 'Named parameters become request.params; query strings arrive in request.query.',
    value: shape.label === 'Custom path…' ? `/${name}` : shape.label,
    validateInput: validateRoutePath
  });
  if (!routePath) return;
  if (!await vscode.workspace.saveAll(false)) return;
  await vscode.window.withProgress({
    location: vscode.ProgressLocation.Notification,
    title: `Generating ${method} ${routePath}`,
    cancellable: false
  }, () => new Promise((resolve, reject) => {
    childProcess.execFile(executable(projectDocument(root)),
      ['generate', 'route', name, '--method', method.toLowerCase(), '--path', routePath,
        '--no-color', '--no-interactive'],
      { cwd: root }, (error, stdout, stderr) => {
        if (error) reject(new Error(stderr.trim() || stdout.trim() || error.message));
        else resolve();
      });
  })).then(async () => {
    const uri = vscode.Uri.file(path.join(root, 'src', 'routes', `${name}.kyna`));
    await vscode.commands.executeCommand('kyna.routes.focus');
    const actions = method === 'GET' ? ['Open endpoint', 'Open route file'] : ['Open route file'];
    const action = await vscode.window.showInformationMessage(
      `Generated and registered ${method} ${routePath}.`, ...actions);
    if (action === 'Open endpoint') {
      await openRouteEndpoint({ method: method.toLowerCase(), path: routePath,
        parameters: [...routePath.matchAll(/:([A-Za-z_][A-Za-z0-9_]*)/g)].map(match => match[1]),
        registryFile: path.join(root, 'src', 'routes', 'index.kyna') });
    } else {
      await vscode.window.showTextDocument(uri);
    }
  }, error => vscode.window.showErrorMessage(`Kyna route generation failed: ${error.message}`));
}

async function configureProject(resource) {
  const root = await resolveProjectRoot(resource);
  if (!root) return;
  const uri = vscode.Uri.file(path.join(root, 'kyna.toml'));
  const document = await vscode.workspace.openTextDocument(uri);
  const source = document.getText();
  const section = /^\s*\[server\][^\n]*\n([\s\S]*?)(?=^\s*\[|(?![\s\S]))/m.exec(source);
  const body = section?.[1] || '';
  const currentHost = body.match(/^\s*host\s*=\s*"([^"]+)"/m)?.[1] || '127.0.0.1';
  const currentPort = body.match(/^\s*port\s*=\s*(\d+)/m)?.[1] || '3000';
  const host = await vscode.window.showInputBox({ title: 'Kyna Backend Host', value: currentHost });
  if (!host) return;
  const port = await vscode.window.showInputBox({
    title: 'Kyna Backend Port', value: currentPort,
    validateInput: value => /^\d+$/.test(value) && Number(value) > 0 && Number(value) <= 65535
      ? undefined : 'Enter a port from 1 to 65535.'
  });
  if (!port) return;
  const newline = source.includes('\r\n') ? '\r\n' : '\n';
  let settings = body;
  for (const [key, value] of [['host', JSON.stringify(host)], ['port', port]]) {
    const field = new RegExp('^([ \\t]*' + key + '[ \\t]*=[ \\t]*)(?:"[^"]*"|[^#\\s]+)', 'm');
    if (field.test(settings)) settings = settings.replace(field, (_, prefix) => prefix + value);
    else settings = key + ' = ' + value + newline + settings;
  }
  const updated = section
    ? source.slice(0, section.index + section[0].length - body.length) + settings + source.slice(section.index + section[0].length)
    : source.trimEnd() + newline + newline + '[server]' + newline + settings;
  const edit = new vscode.WorkspaceEdit();
  edit.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(source.length)), updated);
  if (!await vscode.workspace.applyEdit(edit) || !await document.save()) return;
  vscode.window.showInformationMessage(
    `Kyna backend configured for http://${host}:${port}. kyna.toml now controls Run, Serve, and Dev.`);
}


module.exports = { projectRuns, stopProject, generateIcons, openRouteHandler, openRequest, runProjectTask, openManifest, openProjectFile, openRouteEndpoint, generateRoute, configureProject };
