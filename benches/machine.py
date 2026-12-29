import os
import platform
import socket
from datetime import datetime, timezone
from pathlib import Path


def _read_text(path: str) -> str:
    try:
        return Path(path).read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def cpu_model() -> str:
    for line in _read_text("/proc/cpuinfo").splitlines():
        if line.lower().startswith("model name"):
            return line.split(":", 1)[1].strip()
    return platform.processor() or "unknown"


def physical_cores() -> int | None:
    pairs = set()
    physical_id = None
    core_id = None
    for line in _read_text("/proc/cpuinfo").splitlines() + [""]:
        if not line.strip():
            if physical_id is not None and core_id is not None:
                pairs.add((physical_id, core_id))
            physical_id = None
            core_id = None
            continue
        if line.startswith("physical id"):
            physical_id = line.split(":", 1)[1].strip()
        elif line.startswith("core id"):
            core_id = line.split(":", 1)[1].strip()
    return len(pairs) or None


def memory_bytes() -> int:
    for line in _read_text("/proc/meminfo").splitlines():
        if line.startswith("MemTotal:"):
            parts = line.split()
            return int(parts[1]) * 1024
    return 0


def distro_name() -> str:
    fields = {}
    for line in _read_text("/etc/os-release").splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            fields[key] = value.strip().strip('"')
    return fields.get("PRETTY_NAME") or fields.get("NAME") or "unknown"


def collect_machine_spec(engines: list[dict], cache_methods: dict) -> dict:
    uname = platform.uname()
    return {
        "hostname": socket.gethostname(),
        "cpu_model": cpu_model(),
        "logical_cpus": os.cpu_count(),
        "physical_cores": physical_cores(),
        "memory_bytes": memory_bytes(),
        "kernel_release": uname.release,
        "kernel_version": uname.version,
        "distro": distro_name(),
        "architecture": uname.machine,
        "page_size_bytes": os.sysconf("SC_PAGE_SIZE"),
        "python_version": platform.python_version(),
        "timestamp_utc": datetime.now(timezone.utc).isoformat().replace("+00:00", "Z"),
        "page_cache_methods": cache_methods,
        "engines": engines,
    }
