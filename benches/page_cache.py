import os
import subprocess
from pathlib import Path

DROP_CACHES_PATH = "/proc/sys/vm/drop_caches"
FADVISE_METHOD = "posix_fadvise_dontneed"
DROP_CACHES_METHOD = "drop_caches"
PRELOAD_METHOD = "read_preload"


def detect_cold_cache_method() -> str:
    if os.path.exists(DROP_CACHES_PATH) and os.access(DROP_CACHES_PATH, os.W_OK):
        return DROP_CACHES_METHOD
    return FADVISE_METHOD


def collect_files(paths: list[Path]) -> list[Path]:
    files: list[Path] = []
    seen: set[Path] = set()
    for path in paths:
        if path.is_file():
            resolved = path.resolve()
            if resolved not in seen:
                seen.add(resolved)
                files.append(resolved)
        elif path.is_dir():
            for child in sorted(path.rglob("*")):
                if child.is_file():
                    resolved = child.resolve()
                    if resolved not in seen:
                        seen.add(resolved)
                        files.append(resolved)
    return files


def collect_dependency_files(binary: Path) -> list[Path]:
    try:
        completed = subprocess.run(
            ["ldd", str(binary)],
            check=False,
            capture_output=True,
            text=True,
            timeout=10,
        )
    except (OSError, subprocess.SubprocessError):
        return []
    dependencies = []
    for line in completed.stdout.splitlines():
        for token in line.split():
            if token.startswith("/") and os.path.exists(token):
                dependencies.append(Path(token))
    return dependencies


def evict_files(files: list[Path], method: str) -> dict:
    if method == DROP_CACHES_METHOD:
        os.sync()
        with open(DROP_CACHES_PATH, "w", encoding="ascii") as drop:
            drop.write("3\n")
        return {"method": method, "files": len(files), "bytes": sum(_size(f) for f in files)}
    if method != FADVISE_METHOD:
        raise ValueError(f"unknown cold cache method: {method}")
    evicted = 0
    evicted_bytes = 0
    for path in files:
        try:
            descriptor = os.open(path, os.O_RDONLY)
        except OSError:
            continue
        try:
            os.posix_fadvise(descriptor, 0, 0, os.POSIX_FADV_DONTNEED)
            evicted += 1
            evicted_bytes += _size(path)
        except OSError:
            pass
        finally:
            os.close(descriptor)
    return {"method": method, "files": evicted, "bytes": evicted_bytes}


def preload_files(files: list[Path]) -> dict:
    loaded = 0
    loaded_bytes = 0
    for path in files:
        try:
            descriptor = os.open(path, os.O_RDONLY)
        except OSError:
            continue
        try:
            os.posix_fadvise(descriptor, 0, 0, os.POSIX_FADV_WILLNEED)
            size = 0
            while True:
                chunk = os.read(descriptor, 1024 * 1024)
                if not chunk:
                    break
                size += len(chunk)
            loaded += 1
            loaded_bytes += size
        except OSError:
            pass
        finally:
            os.close(descriptor)
    return {"method": PRELOAD_METHOD, "files": loaded, "bytes": loaded_bytes}


def _size(path: Path) -> int:
    try:
        return path.stat().st_size
    except OSError:
        return 0
