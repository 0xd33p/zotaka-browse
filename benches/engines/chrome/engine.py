import json
import shutil
import subprocess
import tempfile
import threading
import time
from pathlib import Path

import chrome_install
import config
import page_cache
import pss
from config import display_path
from stats import split_work

from .cdp import (
    LAUNCH_FLAGS,
    ChromeHandle,
    CdpConnection,
    create_page,
    navigate_existing,
)


def _snapshot_metrics(ax_tree: dict) -> tuple[int, int]:
    nodes = ax_tree.get("nodes", [])
    if not nodes:
        raise RuntimeError("accessibility snapshot returned no nodes")
    encoded = json.dumps(ax_tree, separators=(",", ":")).encode("utf-8")
    return len(encoded), len(nodes)


class ChromeEngine:
    name = "chrome-headless-shell"

    def __init__(self, binary: Path | None = None):
        self.binary = Path(binary) if binary is not None else chrome_install.ensure_installed()
        self._version_output = self._probe_version()

    def _probe_version(self) -> str:
        completed = subprocess.run(
            [str(self.binary), "--version"],
            check=True,
            capture_output=True,
            text=True,
            timeout=15,
        )
        output = completed.stdout.strip()
        expected = config.CHROME_HEADLESS_SHELL_PIN["version"]
        if expected not in output:
            raise RuntimeError(
                f"chrome-headless-shell version mismatch: expected {expected}, got {output!r}"
            )
        return output

    def metadata(self) -> dict:
        pin = config.CHROME_HEADLESS_SHELL_PIN
        return {
            "name": self.name,
            "version": pin["version"],
            "version_output": self._version_output,
            "pin": {
                "version": pin["version"],
                "platform": pin["platform"],
                "url": pin["url"],
                "archive_sha256": pin["sha256"],
            },
            "binary": {
                "path": display_path(self.binary),
                "bytes": self.binary.stat().st_size,
                "sha256": chrome_install.sha256_file(self.binary),
            },
            "launch_flags": [*LAUNCH_FLAGS, "--user-data-dir=<temp>"],
            "capabilities": config.ENGINE_CAPABILITY_NOTES[self.name],
        }

    def cache_targets(self) -> list[Path]:
        paths = [chrome_install.install_dir(), config.FIXTURES_DIR]
        paths.extend(page_cache.collect_dependency_files(self.binary))
        return page_cache.collect_files(paths)

    def measure_run(self, url: str, ready_expression: str | None, pss_interval_ms: float) -> dict:
        user_data_dir = tempfile.mkdtemp(prefix="ztb-chrome-")
        sampler = pss.PssSampler(interval_ms=pss_interval_ms)
        sampler.start()
        handle: ChromeHandle | None = None
        try:
            started = time.perf_counter()
            handle = ChromeHandle(self.binary, user_data_dir)
            sampler.add_root(handle.process.pid)
            connection = handle.connection
            target_id, session_id = create_page(connection)
            navigate_existing(connection, session_id, url, ready_expression)
            first_tree = connection.call("Accessibility.getFullAXTree", session_id=session_id)
            cold_start_ms = (time.perf_counter() - started) * 1000.0
            snapshot_bytes, node_count = _snapshot_metrics(first_tree)
            snapshot_started = time.perf_counter()
            second_tree = connection.call("Accessibility.getFullAXTree", session_id=session_id)
            snapshot_ms = (time.perf_counter() - snapshot_started) * 1000.0
            _snapshot_metrics(second_tree)
            connection.call("Target.closeTarget", {"targetId": target_id})
            sampler_result = sampler.stop()
            sampler = None
            return {
                "cold_start_ms": round(cold_start_ms, 3),
                "snapshot_ms": round(snapshot_ms, 3),
                "snapshot_bytes": snapshot_bytes,
                "snapshot_nodes": node_count,
                "ok": True,
                **sampler_result,
            }
        finally:
            if sampler is not None:
                try:
                    sampler.stop()
                except RuntimeError:
                    pass
            if handle is not None:
                handle.close()
            shutil.rmtree(user_data_dir, ignore_errors=True)

    def measure_throughput_round(
        self,
        url: str,
        ready_expression: str | None,
        concurrency: int,
        pages: int,
    ) -> dict:
        user_data_dir = tempfile.mkdtemp(prefix="ztb-chrome-tp-")
        handle: ChromeHandle | None = None
        try:
            handle = ChromeHandle(self.binary, user_data_dir)
            connection = handle.connection
            connection.call("Browser.getVersion")
            counts = split_work(pages, concurrency)
            workers: list[tuple[str, int]] = []
            for count in counts:
                if count <= 0:
                    continue
                _, session_id = create_page(connection)
                navigate_existing(connection, session_id, url, ready_expression)
                _snapshot_metrics(
                    connection.call("Accessibility.getFullAXTree", session_id=session_id)
                )
                workers.append((session_id, count))
            started = time.perf_counter()
            errors: list[BaseException] = []

            def worker(session_id: str, page_count: int) -> None:
                try:
                    for _ in range(page_count):
                        navigate_existing(connection, session_id, url, ready_expression)
                        ax_tree = connection.call(
                            "Accessibility.getFullAXTree", session_id=session_id
                        )
                        _snapshot_metrics(ax_tree)
                except BaseException as error:
                    errors.append(error)

            threads = [
                threading.Thread(target=worker, args=(session_id, count), name=f"chrome-tp-{index}")
                for index, (session_id, count) in enumerate(workers)
            ]
            for thread in threads:
                thread.start()
            for thread in threads:
                thread.join()
            elapsed_s = time.perf_counter() - started
            if errors:
                raise errors[0]
            return {
                "pages": pages,
                "elapsed_ms": round(elapsed_s * 1000.0, 3),
                "pages_per_second": round(pages / elapsed_s, 3),
                "concurrency": concurrency,
                "workers": len(workers),
                "warmup_pages_excluded": len(workers),
            }
        finally:
            if handle is not None:
                handle.close()
            shutil.rmtree(user_data_dir, ignore_errors=True)
