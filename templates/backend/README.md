# Kyna backend project

Open this folder in VS Code. Choose **▶ Run or Restart Project** to run the entry point in `kyna.toml`. The task terminal opens immediately. Wait for **Listening on** and use the URL printed there. **■ Stop Project** releases the port. The eye icon toggles **Restart on Save**. When a saved edit fails to compile, the terminal shows the diagnostic and the last working server keeps serving requests.

From a terminal in this folder, use `ky run` for one launch or `ky dev` to watch files. Press Ctrl+C to stop. Use `ky check` to check the project without starting a server.

| Method | Path | Response |
| --- | --- | --- |
| GET | `/` | Project name and readiness |
| GET | `/health` | Health status |
| GET | `/users/42` | Example user with ID `42` |

Click a route in the Kyna sidebar to open its request tester. Replace `:id` with a value before sending. Set the listening host and port under `[server]` in `kyna.toml`. For code layout and language conventions, see [AGENTS.md](AGENTS.md).
