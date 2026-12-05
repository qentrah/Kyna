# Importing a project dependency

The key under the application's `[dependencies]` table is the import name. A bare import of `"shared"` selects the dependency's `[project].entry` from its `kyna.toml`. That source file is the public entry module, and its exports determine what the application can import. The key can differ from both the checkout directory and the library's `[project].name`. A declared key uses the dependency's root exclusively. Use `./` for an explicit local import. See the [module resolution rules](./modules.md#resolving-imports) for search paths and ambiguity diagnostics.

## Create the library and application

Run this in a POSIX shell with `ky` and Git on your `PATH`. The commands use temporary directories and local Git repositories.

```sh
work=$(mktemp -d)
cd "$work"
mkdir -p library-checkout/src app
cat > library-checkout/kyna.toml <<'EOF'
[project]
name = "upstream-library"
entry = "src/public.ky"
EOF
cat > library-checkout/src/public.ky <<'EOF'
export fn answer(): int { return 42; }
fn hidden(): int { return 0; }
EOF
cat > app/kyna.toml <<'EOF'
[project]
name = "example-app"
entry = "main.ky"
EOF
cat > app/main.ky <<'EOF'
import { answer } from "shared";
print(answer());
EOF
printf '/.kyna/\n' > app/.gitignore
```

## Add a local path and restore from a fresh checkout

Run `ky check` in `app` before adding the dependency to see `K4001`, `package 'shared' is not declared in [dependencies]`. Then add it and commit the application with its lockfile.

```sh
cd "$work/app"
ky add shared --path ../library-checkout
ky run

git init -q
git add .
git -c user.name=Example -c user.email=example@example.invalid -c commit.gpgSign=false commit -qm 'Add path dependency'
cd "$work"
git clone -q app app-path-restored
cd app-path-restored
ky install --locked
ky run
```

Both runs print `42`. The restored application sits beside the same library directory. Path dependencies use live files, and the current lockfile format records their canonical absolute paths. Keep the path dependency at that location when restoring the lockfile.

## Pin the same library to a Git revision

```sh
cd "$work/library-checkout"
git init -q
git add .
git -c user.name=Example -c user.email=example@example.invalid -c commit.gpgSign=false commit -qm 'Export answer'
revision=$(git rev-parse HEAD)

cd "$work/app"
ky add shared --git ../library-checkout --rev "$revision"
ky run
git add kyna.toml kyna.lock
git -c user.name=Example -c user.email=example@example.invalid -c commit.gpgSign=false commit -qm 'Pin Git dependency'

cd "$work"
git clone -q app app-git-restored
cd app-git-restored
ky check --json   # K4005 until the locked checkout is installed
ky install --locked
ky run
```

The application uses the same import in both runs and prints `42`. The fresh Git checkout needs `ky install --locked` to restore the exact library revision into `.kyna/git`.

## Diagnose import failures

Use `ky check --json` to see the diagnostic code and source range. The first two errors can be reproduced before adding the dependency and before restoring the Git checkout, respectively. For the third error, change `{ answer }` to `{ hidden }` in the restored application's import.

| Code | Diagnostic |
| --- | --- |
| `K4001` | The requested module could not be resolved. For an undeclared package, the diagnostic also lists the filesystem paths checked. |
| `K4005` | Package `shared` is declared but its installation is missing. |
| `K4004` | The entry module does not export `hidden`. |
