"""Run the README example and check the text benchmark on short documents."""
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/benchmark"))
from compare_text import program


def verify_text(cli: Path, directory: Path, document: str) -> None:
    source, expected = program(document)
    (directory / "README.md").write_bytes(document.encode("utf-8"))
    (directory / "benchmark.ky").write_text(source, encoding="utf-8")
    output = subprocess.check_output([cli, "run", "benchmark.ky"], cwd=directory,
                                     text=True, timeout=120)
    for line in output.splitlines():
        name, _, checksum = line.split()
        count, value = expected.pop(name)
        if int(checksum) != count * value:
            raise ValueError(f"Incorrect {name} checksum for {len(document)} scalars")
    if expected:
        raise ValueError(f"Missing measurements: {sorted(expected)}")


def main(cli: Path) -> None:
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    source = ROOT / "examples/jump"
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        for name in ("main.kyna", "physics.kyna"):
            example = (source / name).read_text(encoding="utf-8")
            if f"```kyna\n{example}```" not in readme:
                raise ValueError(f"Synchronize the README snippet with examples/jump/{name}")
            (folder / name).write_text(example, encoding="utf-8")

        def run(*args: str) -> str:
            return subprocess.check_output(args, cwd=folder, text=True, timeout=120).strip()

        expected = "0 0\n0.5 3.75\n1 5\n1.5 3.75\n2 0"
        if run(str(cli), "run", "main.kyna") != expected or f"```text\n{expected}\n```" not in readme:
            raise ValueError("Unexpected native jump heights or README output")
        run(str(cli), "build", "physics.kyna", "--target", "wasm32-unknown-unknown",
            "--export", "jumpHeight", "-o", "jump.wasm")
        script = """
            import { readFileSync } from 'node:fs';
            const { module, instance } = await WebAssembly.instantiate(readFileSync('jump.wasm'));
            if (WebAssembly.Module.imports(module).length) throw Error('Unexpected host imports');
            const { jumpHeight } = instance.exports;
            for (const t of [0, 0.5, 1, 1.5, 2]) console.log(t, jumpHeight(10, t));
            if (jumpHeight(20, 2) !== 20 || jumpHeight(10, 3) !== 0) throw Error('Jump height');
        """
        if run("node", "--input-type=module", "-e", script) != expected:
            raise ValueError("Native and WebAssembly jump heights differ")
        for doc in ("Kyna 🙂\n", "x" * 4807, "字" * 4808):
            verify_text(cli, folder, doc)
    print("Verified README snippet and short, near-limit and exact-limit text inputs")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
