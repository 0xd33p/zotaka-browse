import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import chrome_install
import config
from engines.chrome import ChromeEngine
from engines.zotaka import ZotakaEngine
from engines.zotaka.protocol import resolve_binaries
from fixture_server import FixtureServer
from runner import _unavailable_result, _unsupported_result


class UnsupportedResultTest(unittest.TestCase):
    def test_unsupported_result_keeps_numbers_empty(self):
        result = _unsupported_result("zotaka", config.fixture_by_name("spa"), "cold_cache", ["js"])
        self.assertEqual(result["status"], "unsupported")
        self.assertEqual(result["samples"], [])
        self.assertEqual(result["throughput_rounds"], [])
        for value in result["metrics"].values():
            self.assertIsNone(value)
        self.assertIn("js", result["reason"])
        unavailable = _unavailable_result("zotaka", config.fixture_by_name("static"), "warm_cache", "missing")
        self.assertEqual(unavailable["status"], "unavailable")
        self.assertEqual(unavailable["samples"], [])


class ChromeDriverTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        binary = chrome_install.binary_path()
        if not binary.is_file():
            raise unittest.SkipTest("pinned chrome-headless-shell not downloaded")
        cls.engine = ChromeEngine()

    def setUp(self):
        self.server = FixtureServer().start()

    def tearDown(self):
        self.server.stop()

    def test_cold_start_and_snapshot_on_static_fixture(self):
        fixture = config.fixture_by_name("static")
        sample = self.engine.measure_run(
            self.server.url(fixture["path"]), fixture["ready_expression"], 5.0
        )
        self.assertGreater(sample["cold_start_ms"], 0)
        self.assertGreaterEqual(sample["snapshot_ms"], 0)
        self.assertGreater(sample["peak_pss_bytes"], 0)
        self.assertGreaterEqual(sample["pss_samples"], 1)
        self.assertEqual(sample["pss_method"], "smaps_rollup")
        self.assertLessEqual(sample["pss_sampling_interval_ms"], 10.0)
        self.assertGreater(sample["snapshot_nodes"], 0)
        self.assertGreater(sample["snapshot_bytes"], 0)

    def test_spa_fixture_renders_and_awaits_ready_signal(self):
        fixture = config.fixture_by_name("spa")
        sample = self.engine.measure_run(
            self.server.url(fixture["path"]), fixture["ready_expression"], 5.0
        )
        self.assertGreater(sample["cold_start_ms"], 0)
        self.assertGreater(sample["snapshot_bytes"], 0)

    def test_throughput_round_reports_pages_per_second(self):
        fixture = config.fixture_by_name("static")
        round_result = self.engine.measure_throughput_round(
            self.server.url(fixture["path"]), fixture["ready_expression"], 2, 4
        )
        self.assertEqual(round_result["pages"], 4)
        self.assertEqual(round_result["concurrency"], 2)
        self.assertEqual(round_result["workers"], 2)
        self.assertGreater(round_result["pages_per_second"], 0)
        self.assertGreater(round_result["elapsed_ms"], 0)


class ZotakaDriverTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        try:
            cli, daemon, _ = resolve_binaries()
        except RuntimeError as error:
            raise unittest.SkipTest(str(error))
        cls.engine = ZotakaEngine(cli, daemon)

    def setUp(self):
        self.server = FixtureServer().start()

    def tearDown(self):
        self.server.stop()

    def test_cold_start_snapshot_and_pss_on_static_fixture(self):
        fixture = config.fixture_by_name("static")
        sample = self.engine.measure_run(
            self.server.url(fixture["path"]), fixture["ready_expression"], 5.0
        )
        self.assertGreater(sample["cold_start_ms"], 0)
        self.assertGreater(sample["snapshot_ms"], 0)
        self.assertGreater(sample["peak_pss_bytes"], 0)
        self.assertGreaterEqual(sample["pss_samples"], 1)
        self.assertEqual(sample["pss_method"], "smaps_rollup")
        self.assertGreater(sample["snapshot_bytes"], 0)
        self.assertEqual(sample["snapshot_generation"], 1)
        self.assertIsNotNone(sample["page_creation_ms"])
        self.assertGreater(sample["page_creation_ms"], 0)

    def test_throughput_round_reuses_sessions(self):
        fixture = config.fixture_by_name("static")
        round_result = self.engine.measure_throughput_round(
            self.server.url(fixture["path"]), fixture["ready_expression"], 2, 4
        )
        self.assertEqual(round_result["pages"], 4)
        self.assertGreater(round_result["pages_per_second"], 0)
        self.assertEqual(round_result["warmup_pages_excluded"], 2)


if __name__ == "__main__":
    unittest.main()
