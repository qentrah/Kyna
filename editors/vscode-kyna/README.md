<p align="center">
  <img src="assets/kyna-k.png" width="112" alt="Kyna logo">
</p>

<h1 align="center">Kyna by Qentrah</h1>

<p align="center"><strong>Write · Check · Run · Inspect</strong></p>

<p align="center">
  A focused, local-first VS Code experience for the Kyna programming language.
</p>

<p align="center">
  <code>v1.0.18</code>&nbsp;&nbsp;
  <code>VS Code 1.85+</code>&nbsp;&nbsp;
  <code>.kyna</code>&nbsp;&nbsp;
  <code>MIT</code>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#feature-showcase">Features</a> ·
  <a href="#commands">Commands</a> ·
  <a href="#configuration">Configuration</a>
</p>

![Kyna Language Support editor illustration](assets/readme/kyna-vscode-hero.png)

Kyna Language Support is the official editor companion for `.kyna` files. It combines a lightweight native VS Code experience with the real Kyna CLI, so editor diagnostics and inspection output stay aligned with the language implementation.

Hover a parameter or local variable to see its [compiler-resolved type and declaration](https://github.com/qentrah/Kyna/issues/64). The extension runs `ky check --types --json` on demand and reuses results for the current document version. Unsaved imports are included.

> **Local-first by design.** Source code stays on your machine. Completion, diagnostics, execution, and compiler inspection use the configured local Kyna CLI.

<table>
  <tr>
    <td width="50%"><strong>✦ Smart editing</strong><br>Highlighting, snippets, contextual completion, symbols, hovers, and definitions.</td>
    <td width="50%"><strong>◆ Live feedback</strong><br>Fast, cancellable compiler diagnostics for the current unsaved buffer.</td>
  </tr>
  <tr>
    <td width="50%"><strong>▶ Native workflow</strong><br>Run, restart, watch, and stop from the editor toolbar. Check from the Command Palette.</td>
    <td width="50%"><strong>⌘ Deep inspection</strong><br>Tokens, syntax tree, HIR, MIR, and source bytes in a dedicated output channel.</td>
  </tr>
</table>

<sub>The artwork in this README is an illustrative editor mockup. The extension follows your selected VS Code theme and native editor UI.</sub>

---

<a id="quick-start"></a>

## 🚀 Quick start

For a new project, run `ky new hello --template minimal` after installing the CLI. Choose **File → Open Folder** and select `hello`. Open `src/main.kyna`, then run `ky check` and `ky run` in the integrated terminal. The starter prints `Hello, Kyna`.

### Requirements

- Visual Studio Code 1.85 or newer
- A Kyna CLI executable, either installed on `PATH` or built inside the current workspace

The extension searches the Cargo output directories `target/debug` and `target/release` for `ky` first and the `kyna` 1.x compatibility alias second. It then falls back to `ky` on `PATH`. You can always select a specific binary with the compatibility setting `kyna.executable`.

### Install

Install the CLI globally for the current user without cloning the repository:

```sh
curl -fsSL https://github.com/qentrah/Kyna/releases/latest/download/install.sh | sh
```

```powershell
irm https://github.com/qentrah/Kyna/releases/latest/download/install.ps1 | iex
```

From a source checkout, install the CLI and extension together:

```sh
make install-all
```

To install only the VS Code extension:

```sh
make vscode-install
```

You can also package and install the VSIX manually:

```sh
make vscode-package
code --install-extension editors/vscode-kyna/kyna-language-support-1.0.18.vsix --force
```

### Start coding

Replace the contents of `src/main.kyna` with this program. It uses an interface to describe each task and a typed array to hold the list.

```kyna
intf Task {
    title: str;
    done: bool;
}

fn describe(task: Task): str {
    return match (task.done) {
        true => "Done";
        false => "Open";
    };
}

const tasks: array<Task> = [{ title: "Try Kyna", done: false }];
print(tasks[0].title + ": " + describe(tasks[0]));
```

Run `ky check`, then `ky run`. The program prints `Try Kyna: Open`. Change `done` to `true` and run it again to see `Try Kyna: Done`. [Language specification](https://github.com/qentrah/Kyna/blob/main/docs/language-spec.md) · [Typed collections](https://github.com/qentrah/Kyna/blob/main/docs/typed-collections.md) · [Runnable examples](https://github.com/qentrah/Kyna/tree/main/examples/language)

The editor immediately enables Kyna highlighting, comments, snippets, completion, symbols, hovers, definitions, and live compiler diagnostics.

Open `kyna.toml` to use the project toolbar, or select the purple Kyna activity-bar icon. The Project panel shows the active project and provides one-click Run, Dev, dependency installation, route generation, backend configuration, and manifest navigation.

The Routes panel groups endpoints by method. Generate static, homepage, `:slug`, or nested multi-parameter routes; click the file icon to edit the handler or the globe icon to open the live endpoint. Route generation saves pending editors before updating the registry, preventing an older unsaved `index.kyna` from hiding a new route.

Formatting is provided by the same local CLI used for diagnostics. Run **Format Document** normally or enable it on save:

```json
{
  "[kyna]": { "editor.formatOnSave": true }
}
```

---

<a id="feature-showcase"></a>

## ✨ Feature showcase

![Kyna completion, diagnostics, and compiler inspection illustration](assets/readme/kyna-vscode-features.png)

### ✦ Language-aware editing

- Syntax highlighting for the canonical `.kyna` extension
- Python-style `#` line comments and Kyna-aware snippets
- Completion for keywords, primitive types, standard-library functions, and declarations in the current document
- Document symbols, hover descriptions, and same-file definitions

### ◆ Imports and contextual completion

- Relative `.kyna` path completion inside `import "..."`
- Exported-member completion after an imported namespace such as `math.`
- Namespace-specific operations after `http.`, `json.`, `toml.`, `xml.`, `fs.`, `process.`, `os.`, `terminal.`, `db.`, and `collections.`
- Inferred response members after `fetch` or `http.fetch`
- Safe-result members—`ok`, `response`, and `error`—after `fetchResult` or `http.tryFetch`

Type a dot after a namespace or import alias to see its members. Inside a local function call, use **Trigger Parameter Hints** to see its signature.

### ◇ Backend projects

`kyna.toml` has dedicated syntax highlighting, completions, and a manifest icon. Generated backend projects use an Express-style composition:

```text
src/main.kyna → src/app.kyna → src/routes/index.kyna → route modules
```

The official injected `http` namespace creates the application. `app.get`, `post`, `put`, `patch`, `delete`, `use`, and `listen` receive contextual completion. Imports such as `import "./routes/users.kyna" as usersRoute;` receive path completion, exported-member completion, and cross-file Go to Definition.

Create a backend with `ky new api --template backend`, open the `api` folder, and run `ky dev`. Visit `/health` at the host and port in `kyna.toml`. The generated handler in `src/routes/health.kyna` returns JSON.

```kyna
export fn show(request: any): any {
    return http.json({ status: "ok" });
}
```

In `src/app.kyna`, hover over `http.server` to see the optional `host: str` and `port: int` settings. Inside its options object, press **Ctrl+Space** for the remaining fields. Set the project address in `kyna.toml` or use **Kyna: Configure Backend**. [Networking guide](https://github.com/qentrah/Kyna/blob/main/docs/networking.md)

Run **Kyna: Generate Route** or use the CLI to create and register a route without hand-editing the registry:

```sh
ky generate route users
ky generate route create-user --method post --path /api/users
ky generate route user-detail --path /teams/:team/users/:user
```

The Kyna sidebar separates project information from a native **Routes** view. Routes are grouped by HTTP method, use method-specific colors, show their handler file and named parameters, and open an HTTP request tester when clicked. With the server running, edit the path and query (replace any `:parameter`), enter headers one per line, and add a body for methods such as POST. **Send request** shows the status, response headers, and formatted JSON or plain text. The file icon opens the handler. The route wizard offers static, single-parameter, nested-parameter, and custom path shapes. Generated handlers expose `request.params` and `request.query`.

### ⚡ Live diagnostics

The extension checks an unsaved buffer 250 ms after editing and publishes compiler errors and warnings directly in VS Code. An older checker process is cancelled when the document changes again, preventing stale diagnostics from replacing newer results.

Live checking sends the current buffer to the local CLI over standard input and supplies the real source path so relative imports still resolve. No temporary source file is written.

### ▶ Run and Check

Inside a project, the editor play button runs the manifest entry point. Press it again to restart, or use the square to stop. The watch button toggles automatic restart when project files are saved. For a standalone source file, the play button runs that file. The Command Palette also offers these file commands.

- **Kyna: Run File** saves and executes the active program.
- **Kyna: Check File** saves and type-checks the active program without running it.

Both commands launch Kyna directly through a managed VS Code task. Output remains visible in a dedicated terminal, compiler colors are preserved, and stale Run/Check terminals are replaced before a new launch.

---

<a id="commands"></a>

## ⌘ Commands

### Project workflows

| Command | Action |
| --- | --- |
| `Kyna: Run Project` | Run the nearest `kyna.toml` entry point. |
| `Kyna: Watch & Restart Development Server` | Watch, check, and restart the backend. |
| `Kyna: Install Project Dependencies` | Resolve Git and local dependencies. |
| `Kyna: Generate Route` | Create a route module and register it in `routes/index.kyna`. |
| `Kyna: Configure Backend` | Set the manifest host and port with validated prompts. |
| `Kyna: Open Project Manifest` | Open the nearest `kyna.toml`. |
| `Kyna: Open Routes Folder` | Reveal the project route modules in Explorer. |

### Inspect the compiler pipeline

The Command Palette exposes the same inspection stages as the CLI:

| Command | Output |
| --- | --- |
| `Kyna: Show Tokens` | Lexer token stream |
| `Kyna: Show Syntax Tree` | Parsed syntax tree |
| `Kyna: Show HIR` | Resolved high-level intermediate representation |
| `Kyna: Show MIR` | Verified mid-level intermediate representation |
| `Kyna: Inspect Source Bytes` | Inspect source encoding and suspicious characters |

Inspection results appear in the **Kyna Compiler** output channel.

---

<a id="configuration"></a>

## ⚙️ Configuration

| Setting | Default | Description |
| --- | --- | --- |
| `kyna.executable` | Empty | Absolute path or command name for the Kyna CLI. Empty auto-detects `ky`, then the `kyna` compatibility alias. |

Example workspace setting:

```json
{
  "kyna.executable": "/absolute/path/to/ky"
}
```

---

## 🛠 Develop the extension

Launch an Extension Development Host from the repository root:

```sh
code --extensionDevelopmentPath="$PWD/editors/vscode-kyna"
```

Verify and rebuild the package:

```sh
python3 build_tools/verify_vscode_extension.py
make vscode-package
```

The package includes the syntax grammar, snippets, icons, README artwork, documentation, and runnable Kyna examples.

---

## 🔒 Privacy and security

The extension has no telemetry and sends no source code to an extension-owned service. All checking, execution, and inspection happens through the configured local Kyna executable.

Running a Kyna program may use its filesystem, process, network, or database capabilities. Review untrusted source before running it. Report vulnerabilities through the repository's private process in [SECURITY.md](https://github.com/qentrah/Kyna/blob/main/SECURITY.md), not through a public issue.

---

## License

Kyna Language Support is available under the [MIT License](LICENSE).

### Backend Explorer colors and authorization

The Explorer marks route folders green (R), controllers blue (C), models orange (M), middleware yellow (W), and type declarations purple (T). Use `.t.ky` for type modules. Colors follow your theme and Explorer decoration settings. To test a protected endpoint, enter the token in the route tester’s masked **Bearer token** field.

### Follow a route through the project

Cmd-click on macOS or Ctrl-click on Windows and Linux inside a quoted import to open its module. Use the same gesture on a route URL registered with an imported handler to jump to its declaration. On a literal passed to `readFile` or `asset`, Go to Definition opens the file relative to the nearest project manifest. F12 is the keyboard equivalent.

Hover over a declaration or imported member to see its kind and signature, followed by the preceding Kyna documentation comment. Put a `#` comment directly above a function to explain what it returns or when to call it.

Select **Kyna CMY** in **Preferences: File Icon Theme** for colored project folders, type modules, images and Markdown posts. In the editor toolbar, green Play starts the project and gray Play restarts it. Stop becomes available when the project has an active task or a recognized shell command. Terminal detection requires VS Code shell integration and observes commands started after extension activation.

For projects that start companion services through npm, set `kyna.useNpmScripts` to true in the trusted workspace. Play runs `npm start` and Watch runs `npm run dev`.

Hover over either parenthesis in `http.server()` to see its return type and the optional host and port. HTTP option objects also show guidance on their braces and property names. Hover over a literal such as `'a'`, `"a"`, `42` or `3.14` to distinguish its type. Both `str` and `string` name the string type. Color themes can style declared type names separately from primitive types.
