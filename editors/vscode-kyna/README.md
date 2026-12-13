<p align="center">
  <img src="assets/kyna-k.png" width="112" alt="Kyna logo">
</p>

<h1 align="center">Kyna Language Support</h1>

<p align="center"><strong>Write · Check · Run · Inspect</strong></p>

<p align="center">
  A focused, local-first VS Code experience for the Kyna programming language.
</p>

<p align="center">
  <code>v1.0.15</code>&nbsp;&nbsp;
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

> **Local-first by design.** Source code stays on your machine. Completion, diagnostics, execution, and compiler inspection use the configured local Kyna CLI.

<table>
  <tr>
    <td width="50%"><strong>✦ Smart editing</strong><br>Highlighting, snippets, contextual completion, symbols, hovers, and definitions.</td>
    <td width="50%"><strong>◆ Live feedback</strong><br>Fast, cancellable compiler diagnostics for the current unsaved buffer.</td>
  </tr>
  <tr>
    <td width="50%"><strong>▶ Native workflow</strong><br>Run and Check actions in CodeLens, the editor toolbar, status bar, and Command Palette.</td>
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
curl -fsSL https://github.com/Up-to-code/Kyna/releases/latest/download/install.sh | sh
```

```powershell
irm https://github.com/Up-to-code/Kyna/releases/latest/download/install.ps1 | iex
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
code --install-extension editors/vscode-kyna/kyna-language-support-1.0.15.vsix --force
```

### Start coding

Open or create a `.kyna` file:

```kyna
fn greet(name: str): str {
    return "Hello " + name;
}

var visits: int = 1;
visits = visits + 1;

const audience = if (visits > 1) {
    "returning visitor"
} else {
    "new visitor"
};

console.log(greet("Kyna"), audience);
```

The editor immediately enables Kyna highlighting, comments, snippets, completion, symbols, hovers, definitions, CodeLens actions, and live compiler diagnostics.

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

Completion retriggers automatically after `.`, `"`, and `/`.

### ◇ Backend projects

`kyna.toml` has dedicated syntax highlighting, completions, and a manifest icon. Generated backend projects use an Express-style composition:

```text
src/main.kyna → src/app.kyna → src/routes/index.kyna → route modules
```

The official injected `http` namespace creates the application. `app.get`, `post`, `put`, `patch`, `delete`, `use`, and `listen` receive contextual completion. Imports such as `import "./routes/users.kyna" as usersRoute;` receive path completion, exported-member completion, and cross-file Go to Definition.

Run **Kyna: Generate Route** or use the CLI to create and register a route without hand-editing the registry:

```sh
ky generate route users
ky generate route users --method post --path /api/users
ky generate route user-detail --path /teams/:team/users/:user
```

The Kyna sidebar separates project information from a native **Routes** view. Routes are grouped by HTTP method, use method-specific colors, show their handler file and named parameters, and open the handler on click. The route wizard offers static, single-parameter, nested-parameter, and custom path shapes. Generated handlers expose `request.params` and `request.query`.

### Imports and statement editing

Hover over an import path or namespace such as `todos` to see the module and its public exports. Type `todos.` for member suggestions. Hover over a handler to see its signature, documentation, and source location. Ctrl-click on Windows or Linux, or Cmd-click on macOS, to open the module or jump to the handler declaration.

Press Enter after a complete call, array, or object assignment to finish it with a semicolon. Disable **Editor: Format On Type** for Kyna to keep semicolons manual.

### ⚡ Live diagnostics

The extension checks an unsaved buffer 250 ms after editing and publishes compiler errors and warnings directly in VS Code. An older checker process is cancelled when the document changes again, preventing stale diagnostics from replacing newer results.

Live checking sends the current buffer to the local CLI over standard input and supplies the real source path so relative imports still resolve. The extension shares unsaved dependencies with the checker through a temporary overlay that it removes after each request.

Hover over a parameter, variable or imported value to see its checked type and declaration. The first hover requests `ky check --types` and caches the result for that document version. Changes to dependencies invalidate the cache. When the file has errors or an older CLI lacks this command, syntax-based hints remain available. See [compiler-resolved hover](https://github.com/qentrah/Kyna/issues/64).

### ▶ Run and Check

Use the editor-title buttons, CodeLens actions, status bar, or Command Palette to run the active file:

- **Kyna: Run** launches the nearest project entry point, or the active file outside a project.
- **Kyna: Run File** (the file icon) runs the active source file even inside a project. HTTP servers show their bound URL in the terminal. Press Ctrl+C to stop.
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

Running a Kyna program may use its filesystem, process, network, or database capabilities. Review untrusted source before running it. Report vulnerabilities through the repository's private process in [SECURITY.md](https://github.com/Up-to-code/Kyna/blob/main/SECURITY.md), not through a public issue.

---

## License

Kyna Language Support is available under the [MIT License](LICENSE).

### Send a project API request

Open **API client** under a project or select the send icon beside a registered route. Each request opens in its own editor tab and keeps its inputs while you switch tabs. Start the project server, choose a method and enter a path. Use **Params** for named path segments, **Query** for a query string, **Headers** for one header per line, and **Body** for JSON. Send the request to inspect its status, elapsed time, response headers and formatted body.

In Kyna source, type a dot after a locally typed instance to complete its fields and methods. Hover a member to see its signature and declaring type, or use Go to Definition to open its declaration. These lookups follow local class inheritance, including overrides and `super`.

Type `http.` and highlight an operation in the suggestion list to see its signature, behavior and a Kyna example. Use **Toggle Suggest Details** (or the disclosure arrow on the selected suggestion) if the details pane is collapsed. Hover the operation after insertion to see the same information. Kyna uses `http.fetch` for both HTTP and HTTPS URLs.

### Project icons and source folders

Select **Preferences: File Icon Theme → Kyna Project Icons** for green project folders, purple type contracts, rose routes and models, and blue middleware and controllers. The Kyna project view uses these icons directly. Explorer badges also identify Kyna source roles with other icon themes.

Use `name.t.ky` or `name.t.kyna` for a type declaration file. Existing `.kyna.d`, `.ky.d` and `.d.ky` forms are supported. For example, `import type { HealthStatus } from "./types/health.t.ky";` imports the interface from a backend project's type folder. Inside the project view, expand a source folder to inspect its files. **Kyna: Create Backend Source Folders** adds missing folders to an existing project.

In a route request, use **Open handler** (the button shows its qualified name) to jump to the function. Add query parameters and headers as key/value rows. Clear a row's checkbox to omit it from a request while keeping its value for the next send.

In Kyna source, semantic highlighting distinguishes imported types, parameters, locals, and object keys. Hover over a return to inspect its declared contract and returned expression. For a returned interface literal, Go to Definition on the key opens its contract field. The same action on a parameter value opens its binding. These editor hints recognize simple expressions and leave complex expression types unresolved. Compiler diagnostics remain the authority for type checking.
