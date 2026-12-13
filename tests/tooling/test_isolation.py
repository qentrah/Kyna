"""Exercise failure paths using mutated Cargo metadata, never edited manifests."""
from copy import deepcopy
import json
import subprocess
import shutil
import sys
import tempfile
from pathlib import Path
import unittest

from isolation_graph import impacted, validate_graph
from verify_isolation import ROOT
from verify_host_exports import check_export
from isolation_map import check_map, measured_times
from verify_units import check_inputs, validate
from unittest.mock import Mock, patch


class IsolationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rules = json.loads((ROOT / "rules.json").read_text())
        cls.base = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT))

    def setUp(self):
        self.data = deepcopy(self.base)
        self.packages = {p["name"]: p for p in self.data["packages"]}

    def reject(self, message):
        with self.assertRaisesRegex(ValueError, message):
            validate_graph(self.rules, self.data, ROOT)

    def dependency(self, package, name):
        return next(d for d in self.packages[package]["dependencies"] if d["name"] == name)

    def test_reverse_consumers_exclude_unrelated_hosts(self):
        self.assertEqual(impacted(self.rules, "ky"), ["ky"])
        self.assertEqual(impacted(self.rules, "kyna-sdk"), ["kyna-sdk", "ky"])
        for host in self.rules["workspaceDependencies"]["kyna-runtime"]:
            self.assertEqual(impacted(self.rules, host),
                             [host, "kyna-runtime", "kyna-compiler", "kyna-sdk", "ky"])

    def test_skip_layer(self):
        self.packages["ky"]["dependencies"].append(self.dependency("kyna-sdk", "kyna-compiler"))
        self.reject("Forbidden dependency ky -> kyna-compiler")

    def test_missing_contract(self):
        self.packages["kyna-sdk"]["dependencies"].remove(self.dependency("kyna-sdk", "kyna-compiler"))
        self.reject("missing dependencies")

    def test_host_became_required(self):
        self.dependency("kyna-runtime", "kyna-gui")["optional"] = False
        self.reject("optional boundary")

    def test_hidden_default_feature(self):
        self.packages["kyna-runtime"]["features"]["default"] = ["interactive"]
        self.reject("Runtime features")

    def test_dependency_cannot_force_optional_host(self):
        self.dependency("kyna-compiler", "kyna-runtime")["features"] = ["interactive-gui"]
        self.reject("Dependency features")

    def test_cli_feature_defaults_are_intentional(self):
        self.dependency("ky", "kyna-sdk")["uses_default_features"] = False
        self.reject("Dependency features")

    def test_forwarding_cannot_activate_an_unrelated_host(self):
        self.packages["kyna-sdk"]["features"]["interactive"].append("kyna-compiler/interactive-gui")
        self.reject("Feature forwarding")

    def test_same_name_outside_workspace(self):
        self.dependency("ky", "kyna-sdk")["path"] = str(ROOT / "another-sdk")
        self.reject("Wrong workspace path")

    def test_target_only_or_build_dependency(self):
        edge = self.dependency("ky", "kyna-sdk")
        for key, value in (("kind", "build"), ("target", "cfg(windows)"), ("rename", "other")):
            with self.subTest(key=key):
                edge[key] = value
                self.reject("Unexpected dependency")
                edge[key] = None

    def test_hidden_source_and_environment_inputs(self):
        deps = Mock()
        expected = {"contract.rs", "unit.rs"}
        for extra in (" /outside/private.rs", "\n# env-dep:APP_MODE=debug"):
            deps.read_text.return_value = "deps.d: contract.rs unit.rs" + extra
            with self.assertRaisesRegex(ValueError, "Unexpected unit build inputs"):
                check_inputs(deps, expected)

    def test_standalone_check_with_only_one_source_and_contract(self):
        # No Cargo workspace, parent, sibling sources or unrelated tests.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for path in ("rules.json", "tests/tooling/verify_units.py", "tests/units/index.rs",
                         "tests/units/measure.rs", "crates/kyna-runtime/src/text/index.rs"):
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / path, root / path)
            cmd = [sys.executable, "-B", "tests/tooling/verify_units.py"]
            def run(*args):
                return subprocess.run([*cmd, *args], cwd=root, capture_output=True, text=True)
            original = run("--unit", "index")
            self.assertEqual(original.returncode, 0, original.stderr)
            self.assertNotEqual(run().returncode, 0)
            (root / "crates/kyna-runtime/src/text/index.rs").rename(root / "candidate.rs")
            self.assertNotEqual(run("--unit", "index").returncode, 0)
            alternate = run("--unit", "index", "--replace", "candidate.rs")
            self.assertEqual(alternate.returncode, 0, alternate.stderr)

    def test_partial_measurements_cannot_replace_workspace_report(self):
        # Resolve the protected destination in a disposable tree.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            script = root / "tests/tooling/verify_units.py"
            script.parent.mkdir(parents=True)
            shutil.copyfile(ROOT / "tests/tooling/verify_units.py", script)
            shutil.copyfile(ROOT / "rules.json", root / "rules.json")
            result = subprocess.run([sys.executable, script, "--unit", "index", "--bench",
                                     "--output", "docs/performance/units.json"],
                                    cwd=root, capture_output=True, text=True)
            self.assertEqual(result.returncode, 2)
            self.assertIn("separate path", result.stderr)

    def test_unit_boundaries(self):
        validate(self.rules)
        for key, value in (("source", "../../ky/src/lib.rs"), ("parent", "src/text/index.rs"),
                           ("owner", "unknown"), ("contract", "")):
            with self.subTest(key=key):
                rules = deepcopy(self.rules)
                rules["isolatedUnits"]["index"][key] = value
                with self.assertRaises(ValueError):
                    validate(rules)

    def test_missing_unit(self):
        rules = deepcopy(self.rules)
        del rules["isolatedUnits"]["index"]
        with self.assertRaisesRegex(ValueError, "exactly one contract"):
            validate(rules)

    def test_missing_or_invalid_raw_data_invalidates_the_map(self):
        valid = dict(iterations=100, samplesNs=list(range(1, 10)), medianNs=5)
        self.assertEqual(measured_times("index", {"range": valid}), {"range": 5})
        for key, value in (("samplesNs", []), ("samplesNs", [float("nan")] * 9),
                           ("samplesNs", [-1] * 9), ("samplesNs", [1] * 9),
                           ("iterations", 0), ("medianNs", True)):
            with self.subTest(key=key, value=value):
                case = {**valid, key: value}
                with self.assertRaisesRegex(ValueError, "index/range"):
                    measured_times("index", {"range": case})
        with self.assertRaisesRegex(ValueError, "Missing benchmark cases"):
            measured_times("index", {})

    def test_stale_measurements(self):
        for key in ("sha256", "contractSha256", "harnessSha256"):
            with self.subTest(key=key), patch("isolation_map.fingerprints", return_value={key: "changed"}):
                with self.assertRaisesRegex(ValueError, "Refresh benchmark"):
                    check_map(self.rules)

    def test_stale_preview(self):
        check_map(self.rules)
        stale = deepcopy(self.rules)
        stale["optionalHosts"]["interactive"].pop()
        with self.assertRaisesRegex(ValueError, "Stale isolation map"):
            check_map(stale)

    def test_packaging_requires_exactly_the_compiler_and_all_hosts(self):
        for mutation in ("missing", "duplicate", "unrelated", "wrong owner"):
            with self.subTest(mutation=mutation):
                rules = deepcopy(self.rules)
                inputs = rules["packagingInputs"]
                hosts = inputs["kyna-compiler"]
                if mutation == "missing":
                    hosts.pop()
                elif mutation == "duplicate":
                    hosts.append(hosts[0])
                elif mutation == "unrelated":
                    hosts.append("kyna-runtime")
                else:
                    inputs["ky"] = inputs.pop("kyna-compiler")
                with self.assertRaisesRegex(ValueError, "Compiler packaging"):
                    validate_graph(rules, self.data, ROOT)

    def test_export_detects_stale_missing_extra_and_wrongly_enabled_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp) / "project"
            host = project / "host"
            host.mkdir(parents=True)
            original = Path(tmp) / "source.rs"
            original.write_bytes(b"original")
            copied = host / "source.rs"
            copied.write_bytes(original.read_bytes())
            manifest = project / "Cargo.toml"
            config = '[dependencies]\nhost={path="host",optional=true}\n[features]\ndefault=[]'
            manifest.write_text(config)
            args = (project, {"host/source.rs": original}, {"host"}, set())
            check_export(*args)
            copied.write_bytes(b"old")
            with self.assertRaisesRegex(ValueError, "Stale host source"):
                check_export(*args)
            copied.unlink()
            with self.assertRaisesRegex(ValueError, "file set"):
                check_export(*args)
            copied.write_bytes(original.read_bytes())
            extra = host / "extra.rs"
            extra.touch()
            with self.assertRaisesRegex(ValueError, "file set"):
                check_export(*args)
            extra.unlink()
            manifest.write_text(config.replace("default=[]", 'default=["dep:host"]'))
            with self.assertRaisesRegex(ValueError, "default features"):
                check_export(*args)

    def test_packaging_cycle(self):
        rules = deepcopy(self.rules)
        rules["packagingInputs"]["kyna-services"] = ["ky"]
        with self.assertRaisesRegex(ValueError, "cycle"):
            impacted(rules, "ky")


if __name__ == "__main__":
    unittest.main()
