const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');
const Module = require('node:module');
const vscode = { window: {}, workspace: {} };
const load = Module._load;
Module._load = function(name, ...args) { return name === 'vscode' ? vscode : load.call(this, name, ...args); };
const { resolveProjectRoot } = require('../src/project-context');
const { readServerAddress } = require('../src/project-commands');
Module._load = load;
test('the sidebar retains the selected manifest and uses its server table', async t => {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'kyna-sidebar-'));
  t.after(() => fs.rmSync(temp, { recursive: true, force: true }));
  const paths = ['minimal', 'backend'].map(name => {
    const root = path.join(temp, name);
    fs.mkdirSync(root);
    return { fsPath: path.join(root, 'kyna.toml') };
  });
  fs.writeFileSync(paths[0].fsPath, '[project]\nname="minimal"');
  fs.writeFileSync(paths[1].fsPath, '[other]\nport=9000\n[server]\nhost="localhost"\nport=3100\n');
  vscode.workspace.findFiles = async () => paths;
  assert.equal(await resolveProjectRoot(undefined, false), undefined);
  vscode.window.activeTextEditor = { document: { fileName: paths[1].fsPath } };
  const backend = await resolveProjectRoot(undefined, false);
  vscode.window.activeTextEditor = undefined;
  assert.equal(await resolveProjectRoot(undefined, false), backend);
  assert.deepEqual(readServerAddress(backend), { host: 'localhost', port: 3100, hasServer: true });
  assert.equal(readServerAddress(path.dirname(paths[0].fsPath)).hasServer, false);
});

test('run restarts the manifest project and watch toggles without passing run-only flags', async () => {
  const { runProjectTask } = require('../src/project-commands');
  const root = path.resolve(__dirname, '../../../templates/backend');
  const file = { fsPath: path.join(root, 'src/app.kyna') };
  const listeners = new Set();
  const executions = [];
  vscode.workspace.saveAll = async () => true;
  vscode.workspace.getWorkspaceFolder = () => undefined;
  vscode.workspace.getConfiguration = () => ({ get: () => 'ky' });
  Object.assign(vscode, {
    Uri: { file: fsPath => ({ fsPath }) }, TaskScope: { Workspace: 1 },
    TaskRevealKind: {}, TaskPanelKind: {},
    ProcessExecution: class { constructor(program, args, options) { Object.assign(this, { program, args, options }); } },
    Task: class { constructor(definition, scope, name, source, process) { Object.assign(this, { definition, process }); } },
    tasks: {
      taskExecutions: executions,
      onDidEndTask(fn) { listeners.add(fn); return { dispose: () => listeners.delete(fn) }; },
      async executeTask(task) {
        const execution = { task, terminate() {
          executions.splice(executions.indexOf(execution), 1);
          for (const fn of listeners) fn({ execution });
        } };
        executions.push(execution);
      }
    }
  });
  await runProjectTask('run', file);
  const first = executions[0];
  await runProjectTask('run', file);
  assert.equal(executions.length, 1);
  assert.notEqual(executions[0], first);
  assert.equal(executions[0].task.process.options.cwd, root);
  assert.deepEqual(executions[0].task.process.args, ['run', '--color', 'always']);
  await runProjectTask('dev', file);
  assert.deepEqual(executions[0].task.process.args, ['dev']);
  await runProjectTask('dev', file);
  assert.equal(executions.length, 0);
});
