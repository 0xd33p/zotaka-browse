import json
import os
import shutil
import signal
import subprocess
import tempfile
import threading
import time
from pathlib import Path

import config
import page_cache
import pss
from process import kill_process_group
from stats import split_work

from .protocol import (
    ZotakaProtocolError,
    binary_info,
    request,
    resolve_binaries,
    wait_for_socket,
    workspace_version,
)


class ZotakaEngine:
    name = "zotaka"

    def __init__(self, cli_binary: Path | None = None, daemon_binary: Path | None = None):
        if cli_binary is None or daemon_binary is None:
            resolved_cli, resolved_daemon, resolved_profile = resolve_binaries()
            cli_binary = resolved_cli if cli_binary is None else cli_binary
            daemon_binary = resolved_daemon if daemon_binary is None else daemon_binary
            self.profile = resolved_profile
        else:
            self.profile = "custom"
        self.cli_binary = Path(cli_binary)
        self.daemon_binary = Path(daemon_binary)
        if not self.cli_binary.is_file():
            raise RuntimeError(f"zotaka CLI binary missing: {self.cli_binary}")
        if not self.daemon_binary.is_file():
            raise RuntimeError(f"zotakad binary missing: {self.daemon_binary}")

    def worker_binary(self) -> Path:
        return self.daemon_binary.parent / "zotaka-worker"

    def metadata(self) -> dict:
        worker = self.worker_binary()
        metadata = {
            "name": self.name,
            "version": workspace_version(),
            "profile": self.profile,
            "binary": binary_info(self.cli_binary),
            "daemon_binary": binary_info(self.daemon_binary),
            "capabilities": config.ENGINE_CAPABILITY_NOTES[self.name],
            "snapshot_format": "v2",
            "limitations": [
                "snapshot v2 omits computed style, boxes, and text geometry by default; geometry is opt-in, parent/child duplicate names are removed, maxTokens trims deepest non-interactive content first, and incomplete trees report canvas/iframe/shadow-root reasons",
                "fetch and XMLHttpRequest support GET and POST with string, URLSearchParams, and FormData bodies through the daemon broker; ES modules, import maps, import.meta, and AbortController are supported",
                "external link stylesheets are not fetched yet",
                "form POST submits application/x-www-form-urlencoded or multipart/form-data with file inputs; actions cover click, type, select, check, hover, scroll, key, navigate, and upload with a default 25 ms settle quiet window",
            ],
        }
        if worker.is_file():
            metadata["worker_binary"] = binary_info(worker)
        return metadata

    def cache_targets(self) -> list[Path]:
        paths = [self.cli_binary, self.daemon_binary, self.worker_binary(), config.FIXTURES_DIR]
        paths.extend(page_cache.collect_dependency_files(self.cli_binary))
        paths.extend(page_cache.collect_dependency_files(self.daemon_binary))
        worker = self.worker_binary()
        if worker.is_file():
            paths.extend(page_cache.collect_dependency_files(worker))
        return page_cache.collect_files(paths)

    def measure_run(self, url: str, ready_expression: str | None, pss_interval_ms: float) -> dict:
        del ready_expression
        temp_dir = tempfile.mkdtemp(prefix="ztb-", dir="/tmp")
        socket_path = Path(temp_dir) / "sock"
        sampler = pss.PssSampler(interval_ms=pss_interval_ms)
        sampler.start()
        process = None
        try:
            env = dict(os.environ)
            env["ZOTAKA_DAEMON_BIN"] = str(self.daemon_binary)
            started = time.perf_counter()
            process = subprocess.Popen(
                [
                    str(self.cli_binary),
                    "open",
                    url,
                    "--json",
                    "--socket",
                    str(socket_path),
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                env=env,
                start_new_session=True,
            )
            sampler.add_root(process.pid)
            sampler.match_arg(str(socket_path))
            line = process.stdout.readline()
            cold_start_ms = (time.perf_counter() - started) * 1000.0
            rest_out, stderr = process.communicate(timeout=15)
            stdout = line + rest_out
            if not stdout.strip():
                raise ZotakaProtocolError(
                    f"zotaka open produced no output (exit {process.returncode}): {stderr.strip()}"
                )
            try:
                result = json.loads(stdout.strip())
            except json.JSONDecodeError as error:
                raise ZotakaProtocolError(f"invalid zotaka output: {stdout!r}: {error}") from error
            if "code" in result and "message" in result and "session" not in result:
                raise ZotakaProtocolError(f"{result['code']}: {result['message']}")
            for daemon_pid in pss.find_pids_with_arg(str(socket_path)):
                sampler.add_root(daemon_pid)
            session_id = result["session"]
            snapshot_started = time.perf_counter()
            snapshot_result = request(
                socket_path,
                {"verb": "snapshot", "session": session_id, "params": None},
            )
            snapshot_ms = (time.perf_counter() - snapshot_started) * 1000.0
            snapshot_text = snapshot_result.get("snapshot") or ""
            if not snapshot_text:
                raise ZotakaProtocolError("snapshot answer was empty")
            sampler_result = sampler.stop()
            sampler = None
            daemon_status = request(
                socket_path,
                {"verb": "daemon.status", "params": None},
            )
            daemon_metrics = daemon_status.get("metrics") or {}
            session_status = request(
                socket_path,
                {"verb": "session.status", "session": session_id, "params": None},
            )
            return {
                "cold_start_ms": round(cold_start_ms, 3),
                "snapshot_ms": round(snapshot_ms, 3),
                "snapshot_bytes": len(snapshot_text.encode("utf-8")),
                "snapshot_generation": snapshot_result.get("generation"),
                "session_start": session_status.get("start"),
                "warm_start_ms": daemon_metrics.get("warm_start_ms"),
                "cold_worker_start_ms": daemon_metrics.get("cold_start_ms"),
                "page_creation_ms": _round_optional(session_status.get("page_create_ms")),
                "ok": True,
                **sampler_result,
            }
        finally:
            if sampler is not None:
                try:
                    sampler.stop()
                except RuntimeError:
                    pass
            if process is not None:
                stop_daemon(socket_path, process)
                kill_process_group(process.pid, signal.SIGKILL)
                try:
                    process.wait(timeout=2.0)
                except Exception:
                    pass
            shutil.rmtree(temp_dir, ignore_errors=True)

    def measure_throughput_round(
        self,
        url: str,
        ready_expression: str | None,
        concurrency: int,
        pages: int,
    ) -> dict:
        del ready_expression
        temp_dir = tempfile.mkdtemp(prefix="ztb-", dir="/tmp")
        socket_path = Path(temp_dir) / "sock"
        process = None
        try:
            process = subprocess.Popen(
                [str(self.daemon_binary), "--socket", str(socket_path)],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                start_new_session=True,
            )
            if not wait_for_socket(socket_path, timeout=5.0):
                raise RuntimeError("zotakad did not become ready")
            counts = split_work(pages, concurrency)
            workers: list[tuple[str, int]] = []
            for count in counts:
                if count <= 0:
                    continue
                warm_act = request(
                    socket_path,
                    {
                        "verb": "act",
                        "params": {"ops": [{"op": "navigate", "args": {"url": url}}]},
                    },
                )
                session_id = warm_act["session"]
                warm_snapshot = request(
                    socket_path,
                    {"verb": "snapshot", "session": session_id, "params": None},
                )
                if not warm_snapshot.get("snapshot"):
                    raise ZotakaProtocolError("empty snapshot during throughput warmup")
                workers.append((session_id, count))
            started = time.perf_counter()
            errors: list[BaseException] = []

            def worker(session_id: str, page_count: int) -> None:
                try:
                    for _ in range(page_count):
                        request(
                            socket_path,
                            {
                                "verb": "act",
                                "session": session_id,
                                "params": {"ops": [{"op": "navigate", "args": {"url": url}}]},
                            },
                        )
                        snapshot_result = request(
                            socket_path,
                            {"verb": "snapshot", "session": session_id, "params": None},
                        )
                        if not snapshot_result.get("snapshot"):
                            raise ZotakaProtocolError("empty snapshot in throughput round")
                except BaseException as error:
                    errors.append(error)

            threads = [
                threading.Thread(target=worker, args=(session_id, count), name=f"zotaka-tp-{index}")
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
            if process is not None:
                stop_daemon(socket_path, process)
                if process.poll() is None:
                    kill_process_group(process.pid, signal.SIGKILL)
                try:
                    process.wait(timeout=2.0)
                except Exception:
                    pass
            shutil.rmtree(temp_dir, ignore_errors=True)


def _round_optional(value):
    if not isinstance(value, (int, float)):
        return None
    return round(float(value), 3)


def stop_daemon(socket_path: Path, daemon_process: subprocess.Popen | None) -> None:
    try:
        request(socket_path, {"verb": "daemon.stop", "params": None}, timeout=2.0)
    except Exception:
        pass
    deadline = time.monotonic() + 2.0
    while time.monotonic() < deadline:
        if not socket_path.exists():
            return
        time.sleep(0.01)
    if daemon_process is not None and daemon_process.poll() is None:
        kill_process_group(daemon_process.pid, signal.SIGKILL)
