"""Exercise failure paths using mutated Cargo metadata, never edited manifests."""
from copy import deepcopy
import json
import subprocess
import unittest

from isolation_graph import impacted, validate_graph
from verify_isolation import ROOT
from isolation_map import check_map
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

    def test_packaging_cycle(self):
        rules = deepcopy(self.rules)
        rules["packagingInputs"]["kyna-services"] = ["ky"]
        with self.assertRaisesRegex(ValueError, "cycle"):
            impacted(rules, "ky")


if __name__ == "__main__":
    unittest.main()
