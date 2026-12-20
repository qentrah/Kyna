import contextlib
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from test_benchmark_comparison import benchmark


class OracleTests(unittest.TestCase):
    def test_builtin_oracles(self):
        programs = Path(benchmark.__file__).parent / "programs"
        for source in programs.glob("*.kyna"):
            if not source.with_suffix(".rs").exists():
                self.assertTrue(source.with_suffix(".expected").is_file(), source)

    def test_wrong_first_result_or_missing_oracle_fails(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "startup.kyna"
            source.write_text("print(42);")
            args = ["benchmark", "--ky", sys.executable, "--programs", folder, "--warmups", "0", "--reps", "1"]
            for expected in (None, "42"):
                if expected:
                    source.with_suffix(".expected").write_text(expected)
                with patch.object(sys, "argv", args), patch.object(benchmark, "run_once", return_value="99"), \
                     contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()) as out:
                    self.assertNotEqual(benchmark.main(), 0)
                    self.assertIn("OUTPUT MISMATCH" if expected else "missing output oracle", out.getvalue())
