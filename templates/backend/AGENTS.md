# Working on this Kyna backend

Start in the folder containing `kyna.toml`. Run `ky check` before starting the service. Run `ky run` for a single launch or `ky dev` to restart on saves. Stop the foreground command with Ctrl+C.

The manifest names the entry file. Top-level statements in `src/main.kyna` run in order. Importing an application factory makes it available; calling it constructs the application. Put startup work before `app.listen()`, which waits for requests.

Use `const name = value;` for immutable bindings and `var name = value;` for mutable bindings. Declare functions with `fn name(parameter: type): result { ... }`. Use `void` when a function returns no value. Export handlers from route modules and register them in `src/routes/index.kyna`. Generate a route with `ky generate route users` and check it through its HTTP endpoint.

The server address comes from the manifest’s `[server]` table. Keep generated routes and middleware in Kyna. See the [language specification](https://github.com/qentrah/Kyna/blob/main/docs/language-spec.md) and [networking guide](https://github.com/qentrah/Kyna/blob/main/docs/networking.md).

## Adding a typed endpoint

Use `src/routes/index.kyna` as the URL map. For example, `app.get("/users/:id", userRoute.show);` maps an HTTP path to the exported function in `src/routes/users/show.kyna`. Group handlers by resource as they grow. Keep the generator markers in the registry so `ky generate route` can add imports and registrations.

Put reusable contracts in `src/types/`. The users handler imports `UserSummary` with `import type { UserSummary } from "../../types/user.kyna";`. It reads the dynamic HTTP value at `request.params.id`, constructs a local value annotated with the interface, and passes that value to `http.json`. Validate incoming JSON before trusting its shape. Use typed function parameters and results for application logic, and keep `any` at the HTTP boundary.

## References for agents

- [Language syntax, functions, control flow, and imports](https://github.com/qentrah/Kyna/blob/main/docs/language-spec.md)
- [Supported types and inference](https://github.com/qentrah/Kyna/blob/main/docs/type-system.md)
- [Standard library namespaces and builtins](https://github.com/qentrah/Kyna/blob/main/docs/stdlib.md)
- [HTTP, JSON, and request failures](https://github.com/qentrah/Kyna/blob/main/docs/networking.md)
