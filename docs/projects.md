# Kyna projects

## Create and run your first project

Run `ky create hello` in a terminal. Press Enter for the minimal program or choose **2** for a backend. Omit the name to enter it at the prompt. The `kyna` executable accepts the same commands.

Use an explicit template to skip the prompt.

```sh
ky create hello --template default
cd hello
ky check
ky run
```

The program prints `Hello, Kyna`. In VS Code, choose **File → Open Folder**, select the folder containing `kyna.toml`, and open `src/main.kyna`. Then change the argument in `greet("Kyna")` to your name, and run `ky run` again. To start in an existing empty directory, run `ky init --template minimal` there.

To start a local API, run the following commands and open [the health endpoint](http://127.0.0.1:3100/health). It returns `{"status":"ok"}`. Press Ctrl+C to stop the server.

```sh
ky create hello-api --template backend
cd hello-api
ky dev
```

`ky create` resolves dependencies in the new directory using the same resolver as `ky install` and writes `kyna.lock`. Both built-in templates use bundled APIs and need no package downloads during creation. In scripts, `ky create NAME --no-interactive` selects the minimal template unless you specify `--template backend`. The names `default` and `minimal` select the same template.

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
port = 3100

[scripts]
check = "ky check"
test = "ky check tests"

[dependencies]
shared = { git = "https://github.com/example/shared-kyna.git", rev = "<commit>" }
local_tools = { path = "../local-tools" }
```

`ky new` and `ky init` retain their scaffold-only behavior. Use `ky init` in an existing empty directory. The CLI refuses unrelated files even with `--force`, which permits replacing known project outputs. Git is initialized only when available and can be disabled with `--no-git`.

The `minimal` template contains a manifest, `src/main.kyna`, `.gitignore`, and README. The `backend` template adds a loopback HTTP service, a tests directory, `.env.example`, and VS Code settings. The application is organized as follows.

```text
src/
├── main.kyna
├── app.kyna
├── middleware/request_logger.kyna
├── types/health.t.ky          # HealthStatus interface
└── routes/
    ├── home.kyna             # GET /
    ├── index.kyna
    └── health.kyna
```

`main.kyna` calls the application factory in `app.kyna` and starts the server. The factory creates an `http.server()` instance and registers middleware before loading handlers from `routes/index.kyna`. Set the host and port for `ky run`, `ky serve`, and `ky dev` in the `[server]` section of `kyna.toml`.

The template follows the [Express route separation example](https://github.com/expressjs/express/blob/43fca52d28a422c8be48fd489cbd4f2d6152bab6/examples/route-separation/index.js). The handlers return Kyna response values. The Rust services runtime handles sockets and HTTP parsing. The application runs without Node.js or Express.

The `/health` handler checks its payload against `HealthStatus` before sending it through `http.json`. Change `status: "ok"` to `status: 42` in `src/routes/health.kyna` and run `ky check` to see the interface mismatch. Restore the string to continue.

Use `ky dev` for the save-and-restart workflow. `ky run dev` is accepted as a compatibility spelling. The watcher checks changed source before restarting and keeps the last good server running when a check fails.

Each command below creates a route module and registers its handler.

```sh
ky generate route users
ky generate route create-user --method post --path /api/users
ky generate route user-detail --path /teams/:team/users/:user
```

Read named segments from `request.params` and query-string values from `request.query`. Generated route modules carry a `# ky:route` identity header so editor tooling can identify the method, path, and exported handler without guessing from the filename.

`ky add` supports Git URLs pinned by `--rev` and local paths. `ky install` resolves exact Git commits into `kyna.lock`. Use `--locked` to fail if the current manifest would produce different lock data. Git checkouts live in `.kyna/git` inside the project. Kyna never executes dependency-provided installation scripts.
