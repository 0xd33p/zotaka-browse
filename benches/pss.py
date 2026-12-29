import json
import os
import subprocess
import sys
from pathlib import Path

PSS_METHOD = "smaps_rollup"


def parse_pss_bytes(smaps_rollup: str) -> int | None:
    for line in smaps_rollup.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[0] == "Pss:":
            return int(parts[1]) * 1024
    return None


def read_pss_bytes(pid: int) -> int | None:
    try:
        descriptor = os.open(f"/proc/{pid}/smaps_rollup", os.O_RDONLY)
    except OSError:
        return None
    try:
        raw = os.read(descriptor, 65536)
    except OSError:
        return None
    finally:
        os.close(descriptor)
    return parse_pss_bytes(raw.decode("ascii", errors="replace"))


def read_children(pid: int) -> set[int]:
    children: set[int] = set()
    task_dir = f"/proc/{pid}/task"
    try:
        tids = os.listdir(task_dir)
    except OSError:
        return children
    for tid in tids:
        try:
            descriptor = os.open(f"{task_dir}/{tid}/children", os.O_RDONLY)
        except OSError:
            continue
        try:
            data = os.read(descriptor, 65536).decode("ascii", errors="replace")
        except OSError:
            continue
        finally:
            os.close(descriptor)
        for token in data.split():
            if token.isdigit():
                children.add(int(token))
    return children


def find_pids_with_arg(arg_value: str) -> list[int]:
    matches = []
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            descriptor = os.open(f"/proc/{entry}/cmdline", os.O_RDONLY)
        except OSError:
            continue
        try:
            raw = os.read(descriptor, 131072)
        except OSError:
            continue
        finally:
            os.close(descriptor)
        args = [part.decode("utf-8", errors="replace") for part in raw.split(b"\0") if part]
        if arg_value in args:
            matches.append(int(entry))
    return matches


class PssSampler:
    def __init__(self, interval_ms: float = 5.0, roots: list[int] | None = None):
        if not (0 < interval_ms <= 10.0):
            raise ValueError("pss sampling interval must be in (0, 10] ms")
        self.interval_ms = float(interval_ms)
        self._pending_roots = [int(pid) for pid in (roots or [])]
        self._pending_match: str | None = None
        self._process: subprocess.Popen | None = None

    def start(self) -> None:
        if self._process is not None:
            raise RuntimeError("pss sampler already started")
        script = Path(__file__).with_name("pss_monitor.py")
        self._process = subprocess.Popen(
            [sys.executable, str(script), "--interval-ms", str(self.interval_ms)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        ready = self._process.stdout.readline()
        if ready.strip() != "READY":
            error = self._process.stderr.read()
            self._terminate()
            raise RuntimeError(f"pss monitor failed to start: {error.strip()}")
        for pid in self._pending_roots:
            self._send(f"ROOT {pid}\n")
        self._pending_roots.clear()
        if self._pending_match is not None:
            self._send(f"MATCH {self._pending_match}\n")
            self._pending_match = None

    def add_root(self, pid: int) -> None:
        pid = int(pid)
        if self._process is not None and self._process.poll() is None:
            self._send(f"ROOT {pid}\n")
        else:
            self._pending_roots.append(pid)

    def match_arg(self, arg_value: str) -> None:
        if self._process is not None and self._process.poll() is None:
            self._send(f"MATCH {arg_value}\n")
        else:
            self._pending_match = arg_value

    def _send(self, line: str) -> None:
        if self._process is None or self._process.stdin is None:
            return
        try:
            self._process.stdin.write(line)
            self._process.stdin.flush()
        except OSError:
            pass

    def stop(self) -> dict:
        process = self._process
        if process is None:
            raise RuntimeError("pss sampler is not running")
        self._send("STOP\n")
        try:
            stdout, stderr = process.communicate(timeout=5.0)
        except subprocess.TimeoutExpired:
            process.kill()
            stdout, stderr = process.communicate()
            self._process = None
            raise RuntimeError(f"pss monitor timed out: {stderr.strip()}")
        self._process = None
        lines = [line for line in stdout.splitlines() if line.strip()]
        if not lines:
            raise RuntimeError(f"pss monitor returned no result: {stderr.strip()}")
        result = json.loads(lines[-1])
        result["pss_sampling_interval_ms"] = self.interval_ms
        return result

    def _terminate(self) -> None:
        if self._process is not None:
            self._process.kill()
            try:
                self._process.wait(timeout=1.0)
            except subprocess.TimeoutExpired:
                pass
            self._process = None
