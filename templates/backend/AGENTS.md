# Working on this Kyna backend

Start in the folder containing `kyna.toml`. Run `ky check` before starting the service. Run `ky run` for a single launch or `ky dev` to restart on saves. Stop the foreground command with Ctrl+C.

The manifest names the entry file. Top-level statements in `src/main.kyna` run in order. Importing an application factory makes it available; calling it constructs the application. Put startup work before `app.listen()`, which waits for requests.

Use `const name = value;` for immutable bindings and `var name = value;` for mutable bindings. Declare functions with `fn name(parameter: type): result { ... }`. Use `void` when a function returns no value. Export handlers from route modules and register them in `src/routes/index.kyna`. Generate a route with `ky generate route users` and check it through its HTTP endpoint.

The server address comes from the manifest’s `[server]` table. Keep generated routes and middleware in Kyna. See the [language specification](https://github.com/qentrah/Kyna/blob/main/docs/language-spec.md) and [networking guide](https://github.com/qentrah/Kyna/blob/main/docs/networking.md).

## Adding a typed endpoint

Use `src/routes/index.kyna` as the URL map. For example, `app.get("/users/:id", userRoute.show);` maps an HTTP path to the exported function in `src/routes/users/show.kyna`. Group handlers by resource as they grow. Keep the generator markers in the registry so `ky generate route` can add imports and registrations.

### File layout

| Location | Responsibility | Example |
| --- | --- | --- |
| `src/routes/` | Map HTTP paths to handlers and apply access checks | `users/show.kyna` |
| `src/controllers/` | Turn application results into HTTP responses | `users.ky` |
| `src/models/` | Construct domain values and implement data operations | `user.ky` |
| `src/types/` | Declare shared interfaces and type aliases | `user.t.ky` |
| `src/middleware/` | Share request handling logic | `bearer.ky` |

For `GET /users/:id`, the route checks authorization and passes the path parameter to the controller. The controller calls the model, which returns a typed `UserSummary`. Keep the HTTP request object at the route boundary. Use explicit types for model parameters and return values:

```kyna
import type { UserSummary } from "../types/user.t.ky";

export fn exampleUser(id: str): UserSummary {
    return { id: id, displayName: "Example user" };
}
```

Use `.t.ky` for declaration modules and `.ky` or `.kyna` for executable source. In the Explorer, T marks types (purple), R routes (green), C controllers (blue), M models (orange), and W middleware (yellow). Nested resource folders inherit the role of their top-level folder under `src`.

## References for agents

- [Language syntax, functions, control flow, and imports](https://github.com/qentrah/Kyna/blob/main/docs/language-spec.md)
- [Supported types and inference](https://github.com/qentrah/Kyna/blob/main/docs/type-system.md)
- [Standard library namespaces and builtins](https://github.com/qentrah/Kyna/blob/main/docs/stdlib.md)
- [HTTP, JSON, and request failures](https://github.com/qentrah/Kyna/blob/main/docs/networking.md)

## Record language gaps when building with Kyna

For each feature, identify which pieces run in Kyna and which rely on another language or runtime. Check the current SDK, CLI, standard library, and runnable examples for a native solution. Verify the limitation with a minimal example or the responsible implementation. Document the working alternative and why it was used.

Search open and closed issues in qentrah/Kyna before filing. Link an existing issue when it covers the gap. For a new verified gap, file a focused GitHub issue with the observed behavior, proposed API or improvement, and an acceptance test. Keep credentials, private data, and local machine paths out of public reports. Record issue links alongside the feature documentation.
