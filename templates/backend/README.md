# Kyna backend project

Open this folder in VS Code. In the integrated terminal, run `ky check`, then `ky dev`. Open `http://127.0.0.1:3000/health` to see the status returned by `src/routes/health.kyna`. Use Ctrl+C to stop the service.

The layout follows the familiar Express separation of concerns:

```text
src/
├── main.kyna                 # process entry
├── app.kyna                  # application composition
├── middleware/request_logger.kyna
└── routes/
    ├── home.kyna             # GET /
    ├── index.kyna            # central route registry
    └── health.kyna           # GET /health
```

The `[server]` section in `kyna.toml` is the single source of truth for the host and port used by `ky run`, `ky serve`, and `ky dev`.

Generate a GET route and a POST route with separate handlers.

```sh
ky generate route users
ky generate route create-user --method post --path /api/users
```
