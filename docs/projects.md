# Kyna projects

Install [Kyna by Qentrah for VS Code](https://marketplace.visualstudio.com/items?itemName=kyna-lang.kyna-language-support) for Kyna file icons, compiler diagnostics, and HTTP server parameter hints.

## Create and run your first project

With `ky` installed, run these commands from the directory where you want to keep your project.

```sh
ky new hello --template minimal
cd hello
ky check
ky run
```

The program prints `Hello, Kyna`. In VS Code, choose **File → Open Folder**, select the folder containing `kyna.toml`, and open `src/main.kyna`. Then change the argument in `greet("Kyna")` to your name, and run `ky run` again. To start in an existing empty directory, run `ky init --template minimal` there.

## Project manifest

Kyna commands search upward from the working directory for `kyna.toml`, so `ky run`, `ky check`, `ky fmt`, `ky dev`, and dependency commands work from project subdirectories.

```toml
[project]
name = "hello-api"
version = "0.1.0"
entry = "src/main.kyna"
template = "backend"

[server]
host = "127.0.0.1"
port = 3000

[scripts]
check = "ky check"
test = "ky check tests"

[dependencies]
shared = { git = "https://github.com/example/shared-kyna.git", rev = "<commit>" }
local_tools = { path = "../local-tools" }
```

`ky new` creates a new directory. `ky init` initializes an existing empty directory and refuses unrelated files; `--force` is limited to known project outputs rather than granting arbitrary overwrite permission. Git is initialized only when available and can be disabled with `--no-git`.

The `minimal` template contains a manifest, `src/main.kyna`, `.gitignore`, and README. The `backend` template adds a loopback HTTP service, test location, `.env.example`, VS Code recommendations/settings, and an Express-style application layout:

```text
src/
├── main.kyna
├── app.kyna
├── middleware/request_logger.kyna
└── routes/
    ├── home.kyna             # GET /
    ├── index.kyna
    └── health.kyna
```

`main.kyna` imports the application factory, `app.kyna` composes the injected `http` runtime with middleware and routes, and `routes/index.kyna` registers individual route modules. The `[server]` section of `kyna.toml` supplies the address for `ky run`, `ky serve`, and `ky dev`. See the [HTTP migration example](./networking.md#moving-from-injected-http-to-an-explicit-import) for the explicit `use std::http;` form.

Use `ky dev` for the save-and-restart workflow. `ky run dev` is accepted as a compatibility spelling. The watcher checks changed source before restarting and keeps the last good server running when a check fails.

`ky generate route` creates a route and wires it into the registry.

```sh
ky generate route users
ky generate route create-user --method post --path /api/users
ky generate route user-detail --path /teams/:team/users/:user
```

Named segments are available in `request.params`; query-string values are available separately in `request.query`. Generated route modules carry a `# ky:route` identity header so editor tooling can identify the method, path, and exported handler without guessing from the filename.

`ky add` supports Git URLs pinned by `--rev` and local paths. `ky install` resolves exact Git commits into `kyna.lock`; `--locked` fails if the current manifest would produce different lock data. Git checkouts are stored under the project's `.kyna/git` directory. Kyna never executes dependency-provided installation scripts. See [Importing a project dependency](./package-imports.md) for a runnable example of both source kinds.

### Backend startup time

The native compiler reuses Cargo’s build output for service applications. The first launch builds the server. Starting the same server again can reuse the linked executable. Editing a route rebuilds the application.

Service-only builds keep the generated source and build artifacts under `kyna-server-project` inside the configured Cargo target or Kyna’s per-user native cache. Keep this directory private. Its separate target prevents an older compiler from supplying stale libraries. The first build after switching to this layout recompiles the dependencies.

In the original [startup experiment](https://github.com/qentrah/Kyna/pull/57) on macOS, the backend template took 5.27–5.30 seconds from launching `ky serve` to a successful `GET /health` before this change. With dependency artifacts already present, the first launch with the new build path took 4.90 seconds and the next two took 0.29 and 0.47 seconds.
