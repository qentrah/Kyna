// Owns project and route tree views.
const vscode = require('vscode');
const path = require('path');
const fs = require('fs');
const { findProjectRoot, resolveProjectRoot } = require('./project-context');
const { routeMethodPresentation, routeIcon, readRoutes } = require('./project-routes');
const { roles, projectRole } = require('./project-roles');
function roleIcon(role, folder) {
  const singular = {types:'type', routes:'route', models:'model', controllers:'controller', middleware:'middleware'};
  const glyph = (folder ? 'folder-' : 'file-') + singular[role];
  return vscode.Uri.file(path.join(__dirname, '../assets/project', glyph + '.svg'));
}
class KynaProjectProvider {
  constructor() { this.changed = new vscode.EventEmitter(); this.onDidChangeTreeData = this.changed.event; }
  refresh() { this.changed.fire(); }
  getTreeItem(item) { return item; }
  async getChildren(parent) {
    if (parent?.kind === 'folder') {
      let entries;
      try { entries = await fs.promises.readdir(parent.directory, {withFileTypes:true}); } catch { return []; }
      return entries
        .sort((a,b) => Number(b.isDirectory()) - Number(a.isDirectory()) || a.name.localeCompare(b.name))
        .map(entry => {
          const file = path.join(parent.directory, entry.name);
          const folder = entry.isDirectory();
          const item = new vscode.TreeItem(entry.name, folder ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.None);
          item.resourceUri = vscode.Uri.file(file);
          const role = projectRole(file);
          if (role || folder) item.iconPath = roleIcon(role || parent.role, folder);
          if (folder) Object.assign(item, {kind:'folder', directory:file, role:parent.role});
          else item.command = {command:'kyna.openProjectFile', title:'Open source', arguments:[file]};
          return item;
        });
    }
    if (parent?.kind !== 'project') return parent ? [] : this.projectRoot();
    const root = parent.root;
    const manifestFile = path.join(root, 'kyna.toml');
    let source = '';
    try { source = fs.readFileSync(manifestFile, 'utf8'); } catch (_) { return []; }
    const host = source.match(/^host\s*=\s*"([^"]+)"/m)?.[1] || '127.0.0.1';
    const port = source.match(/^port\s*=\s*(\d+)/m)?.[1] || '3000';
    const entry = source.match(/^entry\s*=\s*"([^"]+)"/m)?.[1] || 'src/main.kyna';
    const dependencyBlock = source.match(/\[dependencies\]([\s\S]*?)(?=\n\[|$)/)?.[1] || '';
    const dependencyCount = dependencyBlock.split('\n').filter(line => /^\s*[A-Za-z0-9_-]+\s*=/.test(line)).length;
    const detail = (label, description, icon, file = manifestFile) => {
      const item = new vscode.TreeItem(label, vscode.TreeItemCollapsibleState.None);
      item.description = description;
      item.iconPath = new vscode.ThemeIcon(icon);
      item.command = { command: 'kyna.openProjectFile', title: `Open ${label}`, arguments: [file] };
      return item;
    };
    const routesItem = detail('Route registry', `${readRoutes(root).length} registered`, 'type-hierarchy-sub');
    routesItem.command = {
      command: 'kyna.openRoutesFolder', title: 'Open Routes Folder',
      arguments: [vscode.Uri.file(root)]
    };
    return [
      (() => {
        const item = detail('Backend', `http://${host}:${port}`, 'radio-tower');
        item.command = { command: 'kyna.openRouteEndpoint', title: 'Open Backend',
          arguments: [{ path: '/', parameters: [], registryFile: path.join(root, 'src', 'routes', 'index.kyna') }] };
        return item;
      })(),
      Object.assign(detail('API client', 'New request', 'send'), {
        command: { command: 'kyna.openRequest', title: 'New API Request', arguments: [vscode.Uri.file(root)] }
      }),
      detail('Entry point', entry, 'file-code', path.join(root, entry)),
      routesItem,
      ...Object.entries(roles).flatMap(([role, [label, description]]) => {
        const directory = path.join(root, 'src', role);
        if (!fs.statSync(directory, {throwIfNoEntry:false})?.isDirectory()) return [];
        const item = new vscode.TreeItem(label, vscode.TreeItemCollapsibleState.Collapsed);
        return [Object.assign(item, {kind:'folder', directory, role, iconPath:roleIcon(role,true), tooltip:description})];
      }),
      detail('Dependencies', `${dependencyCount}`, 'package'),
      detail('Manifest', 'kyna.toml', 'settings-gear')
    ];
  }
  async projectRoot() {
    const manifests = await vscode.workspace.findFiles('**/kyna.toml', '**/{.git,node_modules,build,build-*,target}/**', 100);
    const roots = new Set(manifests.map(uri => path.dirname(uri.fsPath)));
    const active = vscode.window.activeTextEditor;
    const current = active && findProjectRoot(active.document.fileName);
    if (current) roots.add(current);
    return [...roots].sort().map(root => this.projectHeader(root, root === current || roots.size === 1)).filter(Boolean);
  }
  projectHeader(root, expanded) {
    let source = '';
    try { source = fs.readFileSync(path.join(root, 'kyna.toml'), 'utf8'); } catch (_) { return undefined; }
    const name = source.match(/^name\s*=\s*"([^"]+)"/m)?.[1] || path.basename(root);
    const version = source.match(/^version\s*=\s*"([^"]+)"/m)?.[1] || '0.0.0';
    const header = new vscode.TreeItem(`${name} · ${version}`, expanded ? vscode.TreeItemCollapsibleState.Expanded : vscode.TreeItemCollapsibleState.Collapsed);
    header.description = source.match(/^template\s*=\s*"([^"]+)"/m)?.[1] || 'custom';
    header.iconPath = new vscode.ThemeIcon('package');
    header.kind = 'project';
    header.contextValue = 'kynaProject';
    header.root = root;
    header.tooltip = `Kyna ${header.description} project\n${root}`;
    header.id = root;
    return header;
  }
}

class KynaRoutesProvider {
  constructor() { this.changed = new vscode.EventEmitter(); this.onDidChangeTreeData = this.changed.event; }
  refresh() { this.changed.fire(); }
  getTreeItem(item) { return item; }
  async getChildren(parent) {
    const root = parent?.root || await resolveProjectRoot(undefined, false);
    if (!root) return [];
    const routes = readRoutes(root);
    if (parent?.kind === 'method') return this.routeItems(routes.filter(route => route.method === parent.method));
    if (parent) return [];
    return Object.keys(routeMethodPresentation).flatMap(method => {
      const count = routes.filter(route => route.method === method).length;
      if (!count) return [];
      const presentation = routeMethodPresentation[method];
      const item = new vscode.TreeItem(presentation.label, vscode.TreeItemCollapsibleState.Expanded);
      item.kind = 'method'; item.method = method; item.root = root;
      item.description = `${count} route${count === 1 ? '' : 's'}`;
      item.iconPath = routeIcon(method);
      item.contextValue = 'kynaRouteMethod';
      return [item];
    });
  }
  routeItems(routes) {
    return routes.map(route => {
      const presentation = routeMethodPresentation[route.method];
      const item = new vscode.TreeItem(route.path, vscode.TreeItemCollapsibleState.None);
      item.description = route.alias + '.' + route.handler;
      item.iconPath = routeIcon(route.method);
      item.route = route;
      item.contextValue = route.method === 'get' ? 'kynaRouteGet' : 'kynaRoute';
      item.command = { command: 'kyna.openRoute', title: `Open ${presentation.label} ${route.path}`, arguments: [route] };
      item.accessibilityInformation = { label: `${presentation.label} route ${route.path}` };
      const details = [
        `**${presentation.label} ${route.path}**`, '',
        `Handler: \`${route.alias}.${route.handler}\``,
        `File: \`${path.relative(path.dirname(route.registryFile), route.file)}\``
      ];
      if (route.parameters.length) details.push(`Parameters: ${route.parameters.map(value => `\`:${value}\``).join(', ')}`);
      item.tooltip = new vscode.MarkdownString(details.join('\n\n'));
      return item;
    });
  }
}

const projectDecorations = {
  provideFileDecoration(uri) {
    const name = path.basename(uri.fsPath);
    const role = projectRole(uri.fsPath);
    if (role) {
      const [label, description, badge, , color] = roles[role];
      return { badge, tooltip:label + ' · ' + description, color:new vscode.ThemeColor(color) };
    }
    if (name === 'health.kyna') return { badge: '♥', tooltip: 'Health route', color: new vscode.ThemeColor('testing.iconPassed') };
    return undefined;
  }
};


module.exports = { KynaProjectProvider, KynaRoutesProvider, projectDecorations };
