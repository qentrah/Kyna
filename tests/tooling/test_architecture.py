import tempfile
import unittest
from pathlib import Path
from verify_architecture import violations


class OwnershipTests(unittest.TestCase):
    def test_private_includes_and_dependency_direction(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            rules = {"folders": {}, "crates": {
                "front": {"may_depend_on": ["core"]}, "core": {"may_depend_on": []}}}
            packages = []
            for name in rules["crates"]:
                folder = root / "crates" / name
                (folder / "src").mkdir(parents=True)
                packages.append(dict(name=name, manifest_path=str(folder / "Cargo.toml"),
                                     dependencies=[]))
            packages[0]["dependencies"].append({"name": "core"})
            lib = root / "crates/core/src/lib.rs"
            lib.write_text('include!("local.rs");')
            self.assertEqual(list(violations(root, rules, packages)), [])
            packages[1]["dependencies"].append({"name": "front"})
            lib.write_text('include_str!("../../front/src/other.rs");')
            errors = list(violations(root, rules, packages))
            self.assertEqual(len(errors), 2)
            self.assertIn("core cannot depend on front", errors)
            self.assertTrue(any("includes sibling source" in message for message in errors))
