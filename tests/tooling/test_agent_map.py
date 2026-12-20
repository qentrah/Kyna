"""Check the owner catalog and search quality against the actual workspace."""
from copy import deepcopy
import unittest

from agent_catalog import ROOT, catalog, check_limits, load, owner_of, source_files
from agent_search import references, search, symbols, tokens


class AgentMapTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rules, cls.rows = load()

    def test_all_crates_have_a_standalone_example(self):
        units = [r for r in self.rows.values() if "unit" in r]
        self.assertEqual({r["owner"] for r in units}, set(self.rules["workspaceDependencies"]))
        for row in units:
            self.assertIn(row["parent"], self.rows)
            self.assertIn(row["test"], self.rows)
            self.assertEqual(self.rows[row["parent"]]["owner"], row["owner"])

    def test_non_cargo_paths(self):
        for path, owner in [("docs/agent-map.md", "documentation"),
                            ("tools/npm-installer/package.json", "delivery"),
                            ("editors/vscode-kyna/extension.js", "editor"),
                            ("tests/units/index.rs", "tests")]:
            self.assertEqual(self.rows[path]["owner"], owner)

    def test_new_area_and_overlapping_ownership_fail(self):
        for path in ("unreviewed/new.rs", "crates/unknown/src/lib.rs", "docs2/foo.md"):
            with self.assertRaisesRegex(ValueError, "Unmapped"):
                owner_of(path, self.rules)
        rules = deepcopy(self.rules)
        rules["agentMap"]["areas"]["examples"]["paths"].append("tools/")
        with self.assertRaisesRegex(ValueError, "Ambiguous"):
            owner_of("tools/benchmark/a.rs", rules)

    def test_crate_drift(self):
        rules = deepcopy(self.rules)
        del rules["agentMap"]["owners"]["ky"]
        with self.assertRaisesRegex(ValueError, "ownership"):
            catalog(rules, [])

    def test_size_regression(self):
        check_limits(self.rules, self.rows)
        path = source_files(self.rows)[0]
        rules = deepcopy(self.rules)
        rules["legacySourceLimits"][path] = 0
        with self.assertRaisesRegex(ValueError, "exceeds"):
            check_limits(rules, self.rows)

    def test_symbols_have_working_locations(self):
        for path in source_files(self.rows):
            lines = (ROOT / path).read_text().splitlines()
            for symbol in symbols(path):
                self.assertIn(symbol["name"], lines[symbol["line"] - 1])

    def test_exact_and_descriptive_queries(self):
        for query, unit in [("textRange", "index"), ("unicode scalar range", "index"),
                            ("feature matrix", "observations"), ("for_key", "media_type")]:
            with self.subTest(query=query):
                result = search(query, self.rows, self.rules, 1)[0]
                self.assertEqual(result.get("unit"), unit)
                self.assertTrue(result["score"] > 0)
        self.assertEqual(tokens("HTTPServer"), ["http", "server"])

    def test_references_cover_consumer_and_contract(self):
        paths = {r["path"] for r in references("text_range", self.rows)}
        self.assertTrue({"crates/kyna-runtime/src/text/index.rs", "crates/kyna-runtime/src/text.rs",
                         "tests/units/index.rs"} <= paths)
        with self.assertRaises(ValueError):
            references(".*", self.rows)

    def test_scope_and_no_matches(self):
        subset = {k: v for k, v in self.rows.items() if v["owner"] == "kyna-runtime"}
        self.assertEqual(search("xyzzyunmatchedtoken", subset, self.rules), [])
        self.assertTrue(all(r["owner"] == "kyna-runtime"
                            for r in search("text", subset, self.rules)))
        with self.assertRaises(ValueError):
            search("...", subset, self.rules)


if __name__ == "__main__":
    unittest.main()
