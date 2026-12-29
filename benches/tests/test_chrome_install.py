import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import chrome_install


class ChromeInstallTest(unittest.TestCase):
    def test_sha256_matches_known_vector(self):
        with tempfile.NamedTemporaryFile(delete=False) as handle:
            handle.write(b"abc")
            path = Path(handle.name)
        try:
            self.assertEqual(
                chrome_install.sha256_file(path),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            )
        finally:
            path.unlink(missing_ok=True)

    def test_verify_archive_rejects_wrong_checksum(self):
        with tempfile.NamedTemporaryFile(delete=False) as handle:
            handle.write(b"not the pinned archive")
            path = Path(handle.name)
        try:
            with self.assertRaises(RuntimeError):
                chrome_install.verify_archive(path)
        finally:
            path.unlink(missing_ok=True)

    def test_pin_paths_live_under_downloads(self):
        self.assertIn("downloads", chrome_install.archive_path().parts)
        self.assertIn("downloads", chrome_install.binary_path().parts)
        self.assertEqual(
            chrome_install.binary_path().name,
            "chrome-headless-shell",
        )


if __name__ == "__main__":
    unittest.main()
