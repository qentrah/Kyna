"""Compare the C++ CLI with standalone programs built by the Rust compiler."""

import argparse
import os
from pathlib import Path
import subprocess
import tempfile


def compare(reference_cli, compiler, source, failure_code=None):
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        program = work / ("program.exe" if os.name == "nt" else "program")
        reference = subprocess.run(
            [reference_cli, "run", source, "--no-color"],
            cwd=work, capture_output=True, timeout=30,
        )
        subprocess.run(
            [compiler, "build", source, "-o", program],
            cwd=work, timeout=60, check=True,
        )
        actual = subprocess.run([program], cwd=work, capture_output=True, timeout=30)

    if (reference.returncode == 0) != (failure_code is None):
        raise SystemExit(f"{source.name}: unexpected reference result: {reference!r}")
    fields = ["returncode", "stdout"]
    if failure_code:
        # The C++ reference also renders a source excerpt and stack trace.
        for result in (reference, actual):
            if failure_code.encode() not in result.stderr:
                raise SystemExit(f"{source.name}: expected {failure_code} in {result.stderr!r}")
    else:
        fields.append("stderr")
    for field in fields:
        expected_value = getattr(reference, field)
        actual_value = getattr(actual, field)
        if actual_value != expected_value:
            raise SystemExit(
                f"{source.name}: {field} differs\n"
                f"C++: {expected_value!r}\nnative: {actual_value!r}"
            )
    matched = ', '.join(fields)
    if failure_code:
        matched += f" and diagnostic {failure_code}"
    print(f"{source.name}: matched {matched}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("sources", type=Path, nargs="*", help="successful programs to compare")
    args = parser.parse_args()
    fixtures = Path(__file__).resolve().parent
    root = fixtures.parents[1]
    cases = [(source.resolve(), None) for source in args.sources] or [
        (fixtures / "function_calls.ky", None),
        (root / "examples/language/recursive_functions.kyna", None),
        (fixtures / "conditional_evaluation.ky", None),
        (fixtures / "conditional_failure.ky", "KRT2201"),
        (root / "tests/runtime/failures/division_by_zero.kyna", "KRT2201"),
        (root / "tests/runtime/failures/integer_overflow.kyna", "KRT2204"),
    ]
    for source, failure_code in cases:
        compare(args.reference.resolve(), args.compiler.resolve(), source, failure_code)


if __name__ == "__main__":
    main()
