import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from stats import quantile, split_work, summarize


class StatsTest(unittest.TestCase):
    def test_summarize_spread_uses_linear_p95(self):
        summary = summarize([4, 1, 3, 2])
        self.assertEqual(summary["n"], 4)
        self.assertEqual(summary["min"], 1.0)
        self.assertEqual(summary["max"], 4.0)
        self.assertEqual(summary["median"], 2.5)
        self.assertAlmostEqual(summary["p95"], 3.85)
        self.assertEqual(summary["mean"], 2.5)

    def test_summarize_single_and_empty(self):
        self.assertEqual(
            summarize([10]),
            {"n": 1, "min": 10.0, "median": 10.0, "p95": 10.0, "max": 10.0, "mean": 10.0},
        )
        self.assertIsNone(summarize([]))

    def test_summarize_rounds_requested_digits(self):
        summary = summarize([1.23456, 2.34567, 3.45678], digits=2)
        self.assertEqual(summary["median"], 2.35)
        self.assertEqual(summary["min"], 1.23)
        self.assertEqual(summary["max"], 3.46)
        self.assertEqual(summary["mean"], 2.35)

    def test_quantile_rejects_bad_inputs(self):
        with self.assertRaises(ValueError):
            quantile([], 0.5)
        with self.assertRaises(ValueError):
            quantile([1.0], 1.5)

    def test_split_work_sums_to_total(self):
        self.assertEqual(split_work(10, 4), [3, 3, 2, 2])
        self.assertEqual(split_work(2, 4), [1, 1, 0, 0])
        self.assertEqual(sum(split_work(17, 5)), 17)


if __name__ == "__main__":
    unittest.main()
