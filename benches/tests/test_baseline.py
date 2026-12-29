import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import config


class BaselineTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        candidates = sorted(config.RESULTS_DIR.glob("baseline-*.json"))
        if not candidates:
            raise AssertionError("no recorded baseline file under benches/results")
        cls.path = candidates[-1]
        cls.payload = json.loads(cls.path.read_text(encoding="utf-8"))

    def test_machine_spec_is_complete(self):
        machine = self.payload["machine"]
        for field in (
            "hostname",
            "cpu_model",
            "logical_cpus",
            "memory_bytes",
            "kernel_release",
            "distro",
            "architecture",
            "timestamp_utc",
            "page_cache_methods",
            "engines",
        ):
            self.assertIn(field, machine)
        self.assertGreater(machine["logical_cpus"], 0)
        self.assertGreater(machine["memory_bytes"], 0)
        self.assertIn(machine["page_cache_methods"]["cold"], {"drop_caches", "posix_fadvise_dontneed"})
        self.assertEqual(machine["page_cache_methods"]["warm"], "read_preload")

    def test_pinned_chrome_and_zotaka_engines_are_recorded(self):
        engines = {engine["name"]: engine for engine in self.payload["engines"]}
        self.assertIn("chrome-headless-shell", engines)
        self.assertIn("zotaka", engines)
        chrome = engines["chrome-headless-shell"]
        self.assertTrue(chrome["available"])
        self.assertEqual(chrome["version"], config.CHROME_HEADLESS_SHELL_PIN["version"])
        self.assertEqual(
            chrome["pin"]["archive_sha256"], config.CHROME_HEADLESS_SHELL_PIN["sha256"]
        )
        self.assertTrue(engines["zotaka"]["available"])

    def test_chrome_has_all_fixtures_in_both_cache_series(self):
        results = {
            (item["engine"], item["fixture"], item["series"]): item
            for item in self.payload["results"]
        }
        for fixture in config.FIXTURES:
            for series in config.SERIES:
                result = results[("chrome-headless-shell", fixture["name"], series)]
                self.assertEqual(result["status"], "ok")
                self.assertEqual(len(result["samples"]), self.payload["config"]["runs"])
                self.assertEqual(
                    len(result["throughput_rounds"]), self.payload["config"]["runs"]
                )
                for metric in (
                    "cold_start_ms",
                    "snapshot_ms",
                    "peak_pss_bytes",
                    "throughput_pages_per_second",
                ):
                    summary = result["metrics"][metric]
                    self.assertIsNotNone(summary, f"{metric} missing")
                    self.assertEqual(summary["n"], self.payload["config"]["runs"])
                    for key in ("min", "median", "p95", "max"):
                        self.assertIn(key, summary)
                for sample in result["samples"]:
                    self.assertGreater(sample["cold_start_ms"], 0)
                    self.assertGreaterEqual(sample["snapshot_ms"], 0)
                    self.assertGreater(sample["peak_pss_bytes"], 0)
                    self.assertGreaterEqual(sample["pss_samples"], 1)
                    self.assertEqual(sample["pss_method"], "smaps_rollup")
                    self.assertLessEqual(sample["pss_sampling_interval_ms"], 10.0)
                    self.assertGreater(sample["snapshot_bytes"], 0)
                self.assertLessEqual(
                    result["conditions"]["pss_sampling_interval_ms"], config.MAX_PSS_INTERVAL_MS
                )

    def test_zotaka_numbers_are_recorded_or_explicitly_unsupported(self):
        results = {
            (item["engine"], item["fixture"], item["series"]): item
            for item in self.payload["results"]
        }
        for fixture in config.FIXTURES:
            for series in config.SERIES:
                result = results[("zotaka", fixture["name"], series)]
                if fixture["name"] == "spa":
                    self.assertEqual(result["status"], "unsupported")
                    self.assertEqual(result["samples"], [])
                    self.assertEqual(result["throughput_rounds"], [])
                    for value in result["metrics"].values():
                        self.assertIsNone(value)
                    self.assertIn("js", result["missing_capabilities"])
                else:
                    self.assertEqual(result["status"], "ok")
                    self.assertEqual(len(result["samples"]), self.payload["config"]["runs"])
                    self.assertGreater(result["metrics"]["peak_pss_bytes"]["median"], 0)

    def test_series_are_labelled_and_config_is_explicit(self):
        config_block = self.payload["config"]
        self.assertEqual(config_block["series"], ["cold_cache", "warm_cache"])
        self.assertLessEqual(config_block["pss_sampling_interval_ms"], 10.0)
        self.assertEqual(config_block["pss_method"], "smaps_rollup")
        self.assertGreaterEqual(config_block["runs"], 1)
        for result in self.payload["results"]:
            self.assertIn(result["series"], {"cold_cache", "warm_cache"})
            self.assertIn(result["status"], {"ok", "unsupported", "unavailable"})


if __name__ == "__main__":
    unittest.main()
