# Kyna backend project

Open this folder in VS Code. Choose **▶ Run or Restart Project** to run the entry point in `kyna.toml`. The task terminal opens immediately. Wait for **Listening on** and use the URL printed there. **■ Stop Project** releases the port. The eye icon toggles **Restart on Save**. When a saved edit fails to compile, the terminal shows the diagnostic and the last working server keeps serving requests.

From a terminal in this folder, use `ky run` for one launch or `ky dev` to watch files. Press Ctrl+C to stop. Use `ky check` to check the project without starting a server.

| Method | Path | Response |
| --- | --- | --- |
| GET | `/` | Project name and readiness |
| GET | `/health` | Health status |
| GET | `/users/42` | Bearer-protected example user with ID `42` |

Click a route in the Kyna sidebar to open its request tester. Replace `:id` with a value before sending. Set the listening host and port under `[server]` in `kyna.toml`. For code layout and language conventions, see [AGENTS.md](AGENTS.md).

### Test bearer authorization

Set `KYNA_API_TOKEN` in the environment that starts the server. For example, in a Bash or Zsh terminal:

```sh
export KYNA_API_TOKEN="$(openssl rand -hex 32)"
ky dev
```

In the route tester, choose `GET /users/:id`, change the path to `/users/42`, and enter that token in **Bearer token**. The tester adds the Authorization header. A matching token returns the user. A missing or incorrect token returns HTTP 401 with a Bearer challenge. With the variable unset, the protected route denies access. The home and health routes remain public. Restart the server after changing its environment.
