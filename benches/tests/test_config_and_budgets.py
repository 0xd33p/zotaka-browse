import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import config


class ConfigTest(unittest.TestCase):
    def test_fixture_catalog_has_required_pages(self):
        names = [fixture["name"] for fixture in config.FIXTURES]
        self.assertEqual(names, ["static", "article", "spa", "form", "dom5000"])
        for fixture in config.FIXTURES:
            path = config.FIXTURES_DIR / fixture["path"].lstrip("/")
            self.assertTrue(path.is_file(), path)
        spa = config.fixture_by_name("spa")
        self.assertIn("js", spa["requires"])
        self.assertIsNotNone(spa["ready_expression"])
        self.assertIn("benchReady", spa["ready_expression"])

    def test_capability_gaps_are_explicit(self):
        spa = config.fixture_by_name("spa")
        self.assertEqual(config.missing_capabilities("chrome-headless-shell", spa), [])
        self.assertEqual(set(config.missing_capabilities("zotaka", spa)), {"js", "fetch"})
        for name in ("static", "article", "form", "dom5000"):
            self.assertEqual(config.missing_capabilities("zotaka", config.fixture_by_name(name)), [])
        with self.assertRaises(ValueError):
            config.fixture_by_name("missing")

    def test_chrome_pin_is_complete(self):
        pin = config.CHROME_HEADLESS_SHELL_PIN
        self.assertEqual(pin["version"], "159.0.8154.112")
        self.assertIn(pin["version"], pin["url"])
        self.assertEqual(len(pin["sha256"]), 64)
        int(pin["sha256"], 16)

    def test_budgets_have_architecture_rows_and_empty_zotaka_columns(self):
        budgets = json.loads(config.BUDGETS_PATH.read_text(encoding="utf-8"))
        rows = {row["id"]: row for row in budgets["rows"]}
        expected = {
            "cold_start_static_page",
            "cold_start_js_page",
            "warm_click_to_dom_visible",
            "pss_per_idle_session",
            "sessions_per_gb",
            "binary_size",
            "static_throughput",
        }
        self.assertEqual(set(rows), expected)
        for row_id, row in rows.items():
            self.assertEqual(row["zotaka"], {}, row_id)
            self.assertIn("target", row)
            self.assertIn("chrome_headless_shell", row)
        self.assertEqual(rows["cold_start_static_page"]["target"], {"p50_ms": 20, "p95_ms": 50})
        self.assertEqual(rows["cold_start_js_page"]["target"], {"p50_ms": 100})
        self.assertEqual(rows["warm_click_to_dom_visible"]["target"], {"p50_ms": 10})
        self.assertEqual(rows["pss_per_idle_session"]["target"], {"p50_mb": 20, "p95_mb": 30})
        self.assertEqual(rows["sessions_per_gb"]["target"], {"min": 32})
        self.assertEqual(rows["binary_size"]["target"], {"max_bytes": 31457280})
        self.assertEqual(rows["static_throughput"]["target"], {"min_pages_per_second": 200})
        for row_id in (
            "cold_start_static_page",
            "cold_start_js_page",
            "pss_per_idle_session",
            "binary_size",
            "static_throughput",
        ):
            self.assertIsInstance(rows[row_id]["chrome_headless_shell"], dict, row_id)
        self.assertIsNone(rows["warm_click_to_dom_visible"]["chrome_headless_shell"])
        self.assertIsNone(rows["sessions_per_gb"]["chrome_headless_shell"])

    def test_schema_file_is_json_and_declares_result_shape(self):
        schema = json.loads(config.SCHEMA_PATH.read_text(encoding="utf-8"))
        self.assertEqual(schema["properties"]["schema_version"], {"const": 1})
        self.assertIn("results", schema["properties"])
        result = schema["properties"]["results"]["items"]
        for field in ("engine", "fixture", "series", "status", "samples", "metrics"):
            self.assertIn(field, result["properties"])
        sample = result["properties"]["samples"]["items"]["properties"]
        self.assertIn("page_creation_ms", sample)


if __name__ == "__main__":
    unittest.main()
