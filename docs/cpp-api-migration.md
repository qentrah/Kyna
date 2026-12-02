# Migrating an embedding to the Rust SDK

The Rust distribution ships the Cargo workspace under `share/kyna/sdk`. Add a path dependency on its `crates/kyna-sdk` directory. For development against a checkout, use the same directory under the repository root.

```toml
[dependencies]
kyna-sdk = { path = "../Kyna/crates/kyna-sdk" }
```

Use `kyna_sdk::check_detailed` to check a source string and retrieve its diagnostic code, line, column, and byte range. Use `build` to produce a native host executable or `run` to compile a temporary executable and wait for its exit status. Both use the installed Rust toolchain.

```rust
use std::path::Path;

fn main() -> Result<(), String> {
    let source = "var input: int = 21; print(input * 2);";
    kyna_sdk::build(source, Path::new("double"))?;
    Ok(())
}
```

For a project with imports, call `modules::ModuleProgram::check` with the entry file path, its text, and a `ModuleOptions` value. Set `paths` for module roots, `packages` for dependency aliases, or `overlays` for unsaved editor buffers. The returned program provides `declarations`, `hir`, `mir`, `build`, `run`, and `export_gui_project`. The module error identifies the failing source file.

For a persistent in-process session, retain a `kyna_sdk::Session::default()` and pass each submission to `submit`. The `interactive` Cargo feature enables science and host-service operations in the evaluator. Add `interactive-gui` for GUI operations. Compiled applications automatically select the libraries referenced in the program.

## Register a host operation

Pass the function name, Kyna parameter and result types, and a Rust callback to the session. The checker validates calls before execution. The session also checks values at the Rust boundary when a call goes through `any`. Returning `Err(message)` raises a catchable Kyna host error.

```rust
use kyna_sdk::{host::{HostType, Value}, Session};

fn main() -> Result<(), String> {
    let mut session = Session::default();
    session.register_host_function("double", &[HostType::Int], HostType::Int, |_, args| {
        let [Value::Int(n)] = args else { unreachable!() };
        n.checked_mul(2).map(Value::Int).ok_or_else(|| "integer overflow".into())
    })?;
    session.submit("print(double(21));")
}
```

To invoke a Kyna function passed as an argument, use `context.call(function, arguments)` during the host invocation. Host functions are local to the session that registered them. Arbitrary Rust closures cannot be serialized into executables produced by `build`. Existing C++ binary plugins need a source port. Embedders can expose application operations through registered Rust functions. The SDK has no interface for replacing the implementations of built-in capabilities.
