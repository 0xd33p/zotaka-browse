import ctypes
import mmap
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import config
import page_cache


def resident_pages(path: Path) -> tuple[int, int]:
    size = path.stat().st_size
    page_size = os.sysconf("SC_PAGE_SIZE")
    descriptor = os.open(path, os.O_RDWR)
    mapping = mmap.mmap(
        descriptor,
        0,
        flags=mmap.MAP_PRIVATE,
        prot=mmap.PROT_READ | mmap.PROT_WRITE,
    )
    try:
        pages = size // page_size
        vector = (ctypes.c_ubyte * pages)()
        libc = ctypes.CDLL("libc.so.6")
        address = ctypes.addressof(ctypes.c_char.from_buffer(mapping))
        result = libc.mincore(ctypes.c_void_p(address), ctypes.c_size_t(size), vector)
        if result != 0:
            raise OSError(ctypes.get_errno(), "mincore failed")
        return sum(vector), pages
    finally:
        mapping.close()
        os.close(descriptor)


class PageCacheTest(unittest.TestCase):
    def test_detect_cold_method_is_supported(self):
        method = page_cache.detect_cold_cache_method()
        self.assertIn(method, {page_cache.DROP_CACHES_METHOD, page_cache.FADVISE_METHOD})

    def test_fadvise_evicts_resident_file_pages(self):
        if page_cache.detect_cold_cache_method() == page_cache.DROP_CACHES_METHOD:
            self.skipTest("root host drops caches globally")
        handle, name = tempfile.mkstemp(prefix="fadvise-", dir=config.BENCH_DIR)
        os.close(handle)
        path = Path(name)
        try:
            payload = os.urandom(2 * 1024 * 1024)
            with path.open("wb") as output:
                output.write(payload)
                output.flush()
                os.fsync(output.fileno())
            with path.open("rb") as source:
                source.read()
            before, pages = resident_pages(path)
            self.assertEqual(before, pages)
            report = page_cache.evict_files([path], page_cache.FADVISE_METHOD)
            self.assertEqual(report["files"], 1)
            self.assertEqual(report["bytes"], len(payload))
            after, _ = resident_pages(path)
            self.assertEqual(after, 0)
        finally:
            path.unlink(missing_ok=True)

    def test_preload_warm_resident_file_pages(self):
        handle, name = tempfile.mkstemp(prefix="preload-", dir=config.BENCH_DIR)
        os.close(handle)
        path = Path(name)
        try:
            payload = os.urandom(1024 * 1024)
            with path.open("wb") as output:
                output.write(payload)
                output.flush()
                os.fsync(output.fileno())
            page_cache.evict_files([path], page_cache.FADVISE_METHOD)
            before, _ = resident_pages(path)
            report = page_cache.preload_files([path])
            self.assertEqual(report["method"], page_cache.PRELOAD_METHOD)
            self.assertEqual(report["bytes"], len(payload))
            after, _ = resident_pages(path)
            self.assertGreater(after, before)
        finally:
            path.unlink(missing_ok=True)

    def test_collect_files_deduplicates_and_recurses(self):
        files = page_cache.collect_files([config.FIXTURES_DIR, config.FIXTURES_DIR / "static.html"])
        names = {path.name for path in files}
        self.assertIn("static.html", names)
        self.assertIn("spa-app.js", names)
        self.assertEqual(len(files), len(set(files)))

    @unittest.skipUnless(shutil.which("ldd"), "ldd is not installed")
    def test_collect_dependency_files_for_libc_binary(self):
        dependencies = page_cache.collect_dependency_files(Path("/bin/sh"))
        self.assertTrue(any(str(path).endswith("libc.so.6") for path in dependencies))


if __name__ == "__main__":
    unittest.main()
