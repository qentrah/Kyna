import unittest
from metrics import groups, summarize


class ComparisonTest(unittest.TestCase):
    def row(self, before, after):
        return summarize({"native/game": dict(before=before, after=after, unit="ns")})[0]

    def test_regressions_and_gains_are_independent(self):
        slow = self.row([100, 99, 101], [120, 125, 130])
        fast = self.row([100, 99, 101], [79, 80, 81])
        self.assertEqual(slow["status"], "regression")
        self.assertEqual(fast["status"], "improved")
        self.assertAlmostEqual(next(groups([slow, fast]))[-1], 0)

    def test_band_edges_and_memory_units(self):
        self.assertEqual(self.row([100] * 3, [90] * 3)["status"], "improved")
        self.assertEqual(self.row([100] * 3, [110] * 3)["status"], "regression")
        row = summarize({"check RSS/a": dict(unit="bytes", before=[100] * 3, after=[120] * 3)})[0]
        self.assertEqual(row["status"], "regression")
        self.assertEqual(row["unit"], "bytes")

    def test_overlapping_samples_need_review(self):
        self.assertEqual(self.row([100, 99, 130], [115, 125, 131])["status"], "review")
        self.assertEqual(self.row([100] * 3, [105] * 3)["status"], "within band")

    def test_invalid_or_incomplete_measurements_fail(self):
        for bad in ([2, 2], [0, 1, 1], [1, float("nan"), 1], [1, 2, 3, 4]):
            with self.assertRaises(ValueError):
                self.row([1, 2, 3], bad)
        with self.assertRaises(ValueError):
            summarize({})
