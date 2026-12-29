import hashlib
import os
import stat
import urllib.request
import zipfile
from pathlib import Path

from config import CHROME_HEADLESS_SHELL_PIN, DOWNLOADS_DIR


def pin() -> dict:
    return dict(CHROME_HEADLESS_SHELL_PIN)


def archive_path() -> Path:
    return DOWNLOADS_DIR / CHROME_HEADLESS_SHELL_PIN["archive_name"]


def install_dir() -> Path:
    return DOWNLOADS_DIR / CHROME_HEADLESS_SHELL_PIN["extract_dir_name"]


def binary_path() -> Path:
    return install_dir() / CHROME_HEADLESS_SHELL_PIN["binary_relative"]


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while True:
            chunk = handle.read(1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def verify_archive(path: Path) -> str:
    actual = sha256_file(path)
    expected = CHROME_HEADLESS_SHELL_PIN["sha256"]
    if actual != expected:
        raise RuntimeError(
            f"checksum mismatch for {path}: expected {expected}, got {actual}"
        )
    return actual


def download_archive(force: bool = False) -> dict:
    DOWNLOADS_DIR.mkdir(parents=True, exist_ok=True)
    target = archive_path()
    if target.exists() and not force:
        try:
            actual = verify_archive(target)
            return {
                "path": str(target),
                "sha256": actual,
                "bytes": target.stat().st_size,
                "downloaded": False,
            }
        except RuntimeError:
            target.unlink(missing_ok=True)
    partial = target.with_suffix(target.suffix + ".part")
    request = urllib.request.Request(
        CHROME_HEADLESS_SHELL_PIN["url"],
        headers={"User-Agent": "zotaka-bench"},
    )
    with urllib.request.urlopen(request, timeout=120) as response, partial.open("wb") as handle:
        while True:
            chunk = response.read(1024 * 1024)
            if not chunk:
                break
            handle.write(chunk)
    actual = sha256_file(partial)
    expected = CHROME_HEADLESS_SHELL_PIN["sha256"]
    if actual != expected:
        partial.unlink(missing_ok=True)
        raise RuntimeError(
            f"checksum mismatch for downloaded archive: expected {expected}, got {actual}"
        )
    partial.replace(target)
    return {"path": str(target), "sha256": actual, "bytes": target.stat().st_size, "downloaded": True}


def extract_archive() -> Path:
    target = archive_path()
    verify_archive(target)
    install = install_dir()
    install.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(target) as archive:
        archive.extractall(install)
    for path in install.rglob("*"):
        if path.is_file() and (path.name == "chrome-headless-shell" or ".so" in path.name):
            path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    binary = binary_path()
    if not binary.is_file():
        raise RuntimeError(f"chrome-headless-shell binary missing after extract: {binary}")
    return binary


def ensure_installed() -> Path:
    binary = binary_path()
    if binary.is_file() and os.access(binary, os.X_OK):
        return binary
    archive = archive_path()
    if archive.is_file():
        try:
            verify_archive(archive)
        except RuntimeError:
            archive.unlink()
    download_archive(force=False)
    return extract_archive()


def download_and_report() -> dict:
    archive = download_archive(force=False)
    binary = extract_archive()
    return {
        "version": CHROME_HEADLESS_SHELL_PIN["version"],
        "url": CHROME_HEADLESS_SHELL_PIN["url"],
        "archive_path": str(archive["path"]),
        "archive_sha256": archive["sha256"],
        "archive_bytes": archive["bytes"],
        "binary_path": str(binary),
        "binary_bytes": binary.stat().st_size,
        "binary_sha256": sha256_file(binary),
    }
