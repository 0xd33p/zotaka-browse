import os
import signal
import subprocess
import sys
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import pss


class PssTest(unittest.TestCase):
    def test_parse_pss_prefers_pss_total_line(self):
        text = "Rss:  200 kB\nPss:  120 kB\nPss_Anon:  80 kB\nPss_File:  40 kB\n"
        self.assertEqual(pss.parse_pss_bytes(text), 120 * 1024)
        self.assertIsNone(pss.parse_pss_bytes("Rss: 10 kB\n"))

    def test_read_pss_of_self(self):
        value = pss.read_pss_bytes(os.getpid())
        self.assertIsNotNone(value)
        self.assertGreater(value, 0)
        self.assertIsNone(pss.read_pss_bytes(99999999))

    def test_find_pids_with_arg_finds_child(self):
        marker = f"--zotaka-bench-marker-{os.getpid()}"
        child = subprocess.Popen(
            [sys.executable, "-c", "import time; time.sleep(10)", marker],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            deadline = time.monotonic() + 3.0
            found = []
            while time.monotonic() < deadline:
                found = pss.find_pids_with_arg(marker)
                if child.pid in found:
                    break
                time.sleep(0.01)
            self.assertIn(child.pid, found)
        finally:
            child.kill()
            child.wait()

    def test_read_children_finds_grandchild(self):
        script = (
            "import subprocess, sys, time\n"
            "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(10)'])\n"
            "print(child.pid, flush=True)\n"
            "time.sleep(10)\n"
        )
        parent = subprocess.Popen(
            [sys.executable, "-c", script],
            stdout=subprocess.PIPE,
            text=True,
        )
        try:
            child_pid = int(parent.stdout.readline().strip())
            deadline = time.monotonic() + 3.0
            children = set()
            while time.monotonic() < deadline:
                children = pss.read_children(parent.pid)
                if child_pid in children:
                    break
                time.sleep(0.01)
            self.assertIn(child_pid, children)
            os.kill(child_pid, signal.SIGKILL)
        finally:
            parent.kill()
            parent.wait()
            parent.stdout.close()

    def test_sampler_rejects_interval_above_ten_ms(self):
        with self.assertRaises(ValueError):
            pss.PssSampler(interval_ms=10.5)
        with self.assertRaises(ValueError):
            pss.PssSampler(interval_ms=0)

    def test_sampler_reports_peak_samples_and_interval(self):
        sampler = pss.PssSampler(interval_ms=5.0)
        sampler.start()
        child = subprocess.Popen(
            [sys.executable, "-c", "import time; time.sleep(5)"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
        try:
            sampler.add_root(child.pid)
            time.sleep(0.08)
            result = sampler.stop()
        finally:
            child.kill()
            child.wait()
        self.assertEqual(result["pss_method"], "smaps_rollup")
        self.assertEqual(result["pss_sampling_interval_ms"], 5.0)
        self.assertGreaterEqual(result["pss_samples"], 1)
        self.assertGreater(result["peak_pss_bytes"], 0)
        self.assertGreaterEqual(result["pss_observed_max_gap_ms"], 0)
        self.assertGreaterEqual(result["pss_peak_process_count"], 1)

    def test_sampler_stop_after_no_roots_still_has_one_sample(self):
        sampler = pss.PssSampler(interval_ms=5.0)
        sampler.start()
        time.sleep(0.02)
        result = sampler.stop()
        self.assertGreaterEqual(result["pss_samples"], 1)
        self.assertEqual(result["peak_pss_bytes"], 0)


if __name__ == "__main__":
    unittest.main()
