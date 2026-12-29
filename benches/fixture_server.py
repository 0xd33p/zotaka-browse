import mimetypes
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

from config import FIXTURES_DIR


class _Server(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True


def _content_type(path: Path) -> str:
    suffix = path.suffix.lower()
    explicit = {
        ".html": "text/html; charset=utf-8",
        ".js": "text/javascript; charset=utf-8",
        ".json": "application/json; charset=utf-8",
        ".css": "text/css; charset=utf-8",
        ".svg": "image/svg+xml",
        ".txt": "text/plain; charset=utf-8",
    }
    return explicit.get(suffix) or mimetypes.guess_type(str(path))[0] or "application/octet-stream"


def _make_handler(directory: Path):
    root = directory.resolve()

    class FixtureHandler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self):
            request_path = unquote(urlsplit(self.path).path)
            relative = request_path.lstrip("/") or "static.html"
            candidate = (root / relative).resolve()
            if candidate != root and root not in candidate.parents:
                self._send(404, "text/plain; charset=utf-8", b"not found")
                return
            if not candidate.is_file():
                self._send(404, "text/plain; charset=utf-8", b"not found")
                return
            try:
                body = candidate.read_bytes()
            except OSError:
                self._send(500, "text/plain; charset=utf-8", b"read error")
                return
            self._send(200, _content_type(candidate), body)

        def _send(self, status: int, content_type: str, body: bytes) -> None:
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format, *args):
            return

    return FixtureHandler


class FixtureServer:
    def __init__(self, directory: Path = FIXTURES_DIR):
        self.directory = Path(directory)
        self._server: _Server | None = None
        self._thread: threading.Thread | None = None
        self.port: int | None = None

    def start(self) -> "FixtureServer":
        self._server = _Server(("127.0.0.1", 0), _make_handler(self.directory))
        self.port = self._server.server_address[1]
        self._thread = threading.Thread(
            target=self._server.serve_forever,
            kwargs={"poll_interval": 0.05},
            name="fixture-server",
            daemon=True,
        )
        self._thread.start()
        return self

    @property
    def base_url(self) -> str:
        if self.port is None:
            raise RuntimeError("fixture server is not started")
        return f"http://127.0.0.1:{self.port}"

    def url(self, path: str) -> str:
        return f"{self.base_url}{path}"

    def stop(self) -> None:
        if self._server is not None:
            self._server.shutdown()
            self._server.server_close()
            self._server = None
        if self._thread is not None:
            self._thread.join(timeout=5)
            self._thread = None
        self.port = None

    def __enter__(self) -> "FixtureServer":
        return self.start()

    def __exit__(self, exc_type, exc, traceback) -> None:
        self.stop()
