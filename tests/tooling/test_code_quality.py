"""Regression tests using the built lexer and a disposable Rust candidate."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from verify_code_quality import ROOT, check

CLI = ROOT / "target/debug/ky"
SIGNATURE = "export fn handle(request: any): bool"
EXCEPTION = {"signature": SIGNATURE, "reason": "HTTP request adapter"}


class QualityTests(unittest.TestCase):
    def test_concrete_inference_and_non_code_are_allowed(self) -> None:
        check(CLI, "ok.ky", '# any\nvar name = "any"; fn id(x: int) { return x; }', None)

    def test_dynamic_local_and_nested_types_are_rejected(self) -> None:
        for source in ("var x: any;", "var xs: array<any> = [];", "fn bad(x: any): void {}"):
            with self.subTest(source=source), self.assertRaisesRegex(ValueError, "bad.ky:1:"):
                check(CLI, "bad.ky", source, None)

    def test_signature_exception_is_local_to_the_header(self) -> None:
        check(CLI, "api.ky", SIGNATURE + " { return true; }", EXCEPTION)
        for extra in (" { var x: any; return true; }", " { return true; } var x: any;"):
            with self.subTest(extra=extra), self.assertRaisesRegex(ValueError, "replace any"):
                check(CLI, "api.ky", SIGNATURE + extra, EXCEPTION)

    def test_stale_or_blank_exceptions_fail(self) -> None:
        with self.assertRaisesRegex(ValueError, "stale"):
            check(CLI, "api.ky", "export fn handle(request: str): bool { return true; }", EXCEPTION)
        with self.assertRaisesRegex(ValueError, "invalid"):
            check(CLI, "api.ky", SIGNATURE + " { return true; }", dict(EXCEPTION, reason=""))

    def test_unsafe_candidate_cannot_opt_out(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            candidate = Path(tmp) / "candidate.rs"
            source = (ROOT / "crates/kyna-gui/src/dimensions.rs").read_text()
            candidate.write_text(source + "\n#[allow(dead_code, unsafe_code)] pub(super) unsafe fn bypass() {}\n")
            result = subprocess.run([sys.executable, "-B", ROOT / "tests/tooling/verify_units.py",
                                     "--unit", "dimensions", "--replace", candidate],
                                    capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("E0453", result.stderr)


if __name__ == "__main__":
    CLI = Path(sys.argv.pop(1)).resolve()
    unittest.main()
