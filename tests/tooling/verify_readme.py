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
    example = (ROOT / "examples/http_status.kyna").read_text(encoding="utf-8")
    if "ky run examples/http_status.kyna" not in readme:
        raise ValueError("Check the README quick start command")
    if f"```kyna\n{example}```" not in readme:
        raise ValueError("Synchronize the README snippet with examples/http_status.kyna")
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        (folder / "http_status.kyna").write_text(example, encoding="utf-8")
        result = subprocess.check_output([cli, "run", "http_status.kyna"], cwd=folder,
                                         text=True, timeout=120)
        if result.strip() != "Not Found":
            raise ValueError(f"Unexpected quick start output: {result!r}")
        for doc in ("Kyna 🙂\n", "x" * 4807, "字" * 4808):
            verify_text(cli, folder, doc)
    print("Verified README snippet and short, near-limit and exact-limit text inputs")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
