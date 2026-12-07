"""Regression checks for affected workload selection and local input tracking."""
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import run


class LocalBenchTests(unittest.TestCase):
    def test_shared_and_specialized_changes(self):
        self.assertEqual(run.affected([]), set())
        self.assertEqual(run.affected(["crates/kyna-compiler/src/backend/native.rs",
                                       "crates/kyna-science/src/lib.rs"]), {"native", "science"})
        self.assertEqual(run.affected(["crates/kyna-compiler/src/evaluator/expression.rs"]),
                         set(run.REPL))
        self.assertEqual(run.affected(["crates/kyna-runtime/src/lib.rs"]), run.ALL)

    def test_snapshot_includes_add_edit_delete_and_excludes_results(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(run, "ROOT", Path(tmp)):
            subprocess.run(["git", "init", "-q", tmp], check=True)
            source = Path(tmp, "crates", "example.rs")
            source.parent.mkdir()
            source.write_text("before")
            first = run.snapshot()
            self.assertEqual(set(first), {"crates/example.rs"})
            subprocess.run(["git", "-C", tmp, "add", "crates"], check=True)
            source.write_text("after")
            self.assertNotEqual(first, run.snapshot())
            source.unlink()
            Path(tmp, "target").mkdir()
            Path(tmp, "target/latest.json").touch()
            self.assertEqual(run.snapshot(), {})

    def test_noise_and_slowdown_signals(self):
        self.assertEqual(run.comparison([1, 2, 3], [2, 3, 4]), "Sample ranges overlap")
        self.assertEqual(run.comparison([1, 2, 3], [4, 5, 6]), "Slower across all samples")
        self.assertEqual(run.comparison([], [1]), "First sample")


if __name__ == "__main__":
    unittest.main()
