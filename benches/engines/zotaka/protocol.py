import hashlib
import json
import os
import socket
import time
from pathlib import Path

import config


class ZotakaProtocolError(RuntimeError):
    pass


def resolve_binaries() -> tuple[Path, Path, str]:
    env_cli = os.environ.get("ZOTAKA_BIN")
    env_daemon = os.environ.get("ZOTAKA_DAEMON_BIN")
    if env_cli or env_daemon:
        if not (env_cli and env_daemon):
            raise RuntimeError("set both ZOTAKA_BIN and ZOTAKA_DAEMON_BIN or neither")
        return Path(env_cli), Path(env_daemon), "env"
    for profile in ("release", "debug"):
        directory = config.REPO_ROOT / "target" / profile
        cli = directory / "zotaka"
        daemon = directory / "zotakad"
        if cli.is_file() and daemon.is_file():
            return cli, daemon, profile
    raise RuntimeError(
        "zotaka binaries not found; run `cargo build --release` or set ZOTAKA_BIN and ZOTAKA_DAEMON_BIN"
    )


def workspace_version() -> str:
    for line in (config.REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8").splitlines():
        stripped = line.strip()
        if stripped.startswith("version") and "=" in stripped:
            return stripped.split("=", 1)[1].strip().strip('"')
    return "unknown"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while True:
            chunk = handle.read(1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def binary_info(path: Path) -> dict:
    return {
        "path": config.display_path(path),
        "bytes": path.stat().st_size,
        "sha256": sha256(path),
    }


def request(socket_path: Path, payload: dict, timeout: float = 15.0) -> dict:
    sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    sock.settimeout(timeout)
    try:
        sock.connect(str(socket_path))
        encoded = json.dumps(payload, separators=(",", ":")).encode("utf-8") + b"\n"
        sock.sendall(encoded)
        data = b""
        while b"\n" not in data:
            chunk = sock.recv(65536)
            if not chunk:
                break
            data += chunk
    finally:
        sock.close()
    if not data.strip():
        raise ZotakaProtocolError("daemon closed the connection without a response")
    line = data.split(b"\n", 1)[0]
    response = json.loads(line)
    if not response.get("ok"):
        error = response.get("error") or {}
        raise ZotakaProtocolError(
            f"{error.get('code', 'unknown')}: {error.get('message', 'protocol error')}"
        )
    return response.get("result")


def wait_for_socket(socket_path: Path, timeout: float = 5.0) -> bool:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        probe = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            probe.settimeout(0.2)
            probe.connect(str(socket_path))
            return True
        except OSError:
            time.sleep(0.001)
        finally:
            probe.close()
    return False
