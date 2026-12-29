import json
import os
import select
import signal
import threading
import time
from pathlib import Path

from process import spawn_pipe_process

LAUNCH_FLAGS = [
    "--headless",
    "--no-sandbox",
    "--disable-gpu",
    "--disable-dev-shm-usage",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    "--disable-background-timer-throttling",
    "--disable-renderer-backgrounding",
    "--disable-backgrounding-occluded-windows",
    "--disable-component-update",
    "--disable-default-apps",
    "--disable-sync",
    "--metrics-recording-only",
    "--mute-audio",
    "--hide-scrollbars",
    "--remote-debugging-pipe",
]


class CdpError(RuntimeError):
    pass


class CdpConnection:
    def __init__(self, write_fd: int, read_fd: int):
        self._write_fd = write_fd
        self._read_fd = read_fd
        self._write_lock = threading.Lock()
        self._pending_lock = threading.Lock()
        self._pending: dict[int, tuple[threading.Event, dict]] = {}
        self._next_id = 0
        self._events_condition = threading.Condition()
        self._events: list[dict] = []
        self._closed = False
        self._reader = threading.Thread(target=self._read_loop, name="cdp-reader", daemon=True)
        self._reader.start()

    def call(
        self,
        method: str,
        params: dict | None = None,
        session_id: str | None = None,
        timeout: float = 20.0,
    ) -> dict:
        with self._pending_lock:
            self._next_id += 1
            message_id = self._next_id
        message = {"id": message_id, "method": method}
        if params is not None:
            message["params"] = params
        if session_id is not None:
            message["sessionId"] = session_id
        waiter = threading.Event()
        holder: dict = {}
        with self._pending_lock:
            self._pending[message_id] = (waiter, holder)
        try:
            self._send(message)
        except OSError as error:
            with self._pending_lock:
                self._pending.pop(message_id, None)
            raise CdpError(f"failed to send {method}: {error}") from error
        if not waiter.wait(timeout):
            with self._pending_lock:
                self._pending.pop(message_id, None)
            raise TimeoutError(f"cdp call timed out: {method}")
        response = holder.get("message", {})
        if "error" in response:
            error = response["error"]
            raise CdpError(f"{method}: {error.get('message')} (code {error.get('code')})")
        return response.get("result", {})

    def _send(self, message: dict) -> None:
        payload = json.dumps(message, separators=(",", ":")).encode("utf-8") + b"\0"
        with self._write_lock:
            view = memoryview(payload)
            while view:
                written = os.write(self._write_fd, view)
                view = view[written:]

    def _read_loop(self) -> None:
        buffer = b""
        while True:
            with self._events_condition:
                if self._closed:
                    break
            try:
                ready, _, _ = select.select([self._read_fd], [], [], 0.05)
            except (OSError, ValueError):
                break
            if not ready:
                continue
            try:
                chunk = os.read(self._read_fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            buffer += chunk
            while b"\0" in buffer:
                raw, buffer = buffer.split(b"\0", 1)
                if not raw:
                    continue
                try:
                    message = json.loads(raw)
                except json.JSONDecodeError:
                    continue
                self._dispatch(message)
        with self._events_condition:
            self._closed = True
            self._events_condition.notify_all()
        with self._pending_lock:
            for waiter, holder in self._pending.values():
                holder["message"] = {"error": {"message": "cdp connection closed", "code": -1}}
                waiter.set()
            self._pending.clear()

    def _dispatch(self, message: dict) -> None:
        if "id" in message:
            with self._pending_lock:
                waiter = self._pending.pop(message["id"], None)
            if waiter is not None:
                event, holder = waiter
                holder["message"] = message
                event.set()
            return
        with self._events_condition:
            self._events.append(message)
            self._events_condition.notify_all()

    def event_count(self) -> int:
        with self._events_condition:
            return len(self._events)

    def wait_for_event(
        self,
        method: str,
        session_id: str | None = None,
        since_index: int = 0,
        timeout: float = 20.0,
    ) -> dict:
        deadline = time.monotonic() + timeout
        with self._events_condition:
            while True:
                for message in self._events[since_index:]:
                    if message.get("method") == method and (
                        session_id is None or message.get("sessionId") == session_id
                    ):
                        return message
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise TimeoutError(f"timed out waiting for cdp event {method}")
                if self._closed:
                    raise CdpError(f"connection closed while waiting for {method}")
                self._events_condition.wait(remaining)

    def close(self) -> None:
        with self._events_condition:
            self._closed = True
            self._events_condition.notify_all()
        try:
            os.close(self._write_fd)
        except OSError:
            pass
        self._reader.join(timeout=1.0)
        try:
            os.close(self._read_fd)
        except OSError:
            pass


class ChromeHandle:
    def __init__(self, binary: Path, user_data_dir: str):
        argv = [str(binary), *LAUNCH_FLAGS, f"--user-data-dir={user_data_dir}"]
        self.process = spawn_pipe_process(argv)
        self.connection = CdpConnection(self.process.write_fd, self.process.read_fd)

    def close(self) -> None:
        self.process.kill_group(signal.SIGKILL)
        self.process.reap()
        self.connection.close()


def _ready_script(ready_expression: str, timeout_seconds: float = 10.0) -> str:
    limit_ms = int(timeout_seconds * 1000)
    return (
        "new Promise((resolve, reject) => {"
        "const started = performance.now();"
        "const check = () => {"
        f"if ({ready_expression}) resolve(true);"
        f"else if (performance.now() - started > {limit_ms}) reject(new Error('bench readiness timeout'));"
        "else setTimeout(check, 1);"
        "};"
        "check();"
        "})"
    )


def await_ready(connection: CdpConnection, session_id: str, ready_expression: str | None) -> None:
    if not ready_expression:
        return
    result = connection.call(
        "Runtime.evaluate",
        {"expression": _ready_script(ready_expression), "awaitPromise": True, "returnByValue": True},
        session_id=session_id,
        timeout=15.0,
    )
    if "exceptionDetails" in result:
        raise RuntimeError(f"page readiness failed: {result['exceptionDetails']}")


def create_page(connection: CdpConnection) -> tuple[str, str]:
    created = connection.call("Target.createTarget", {"url": "about:blank"})
    target_id = created["targetId"]
    attached = connection.call("Target.attachToTarget", {"targetId": target_id, "flatten": True})
    session_id = attached["sessionId"]
    connection.call("Page.enable", session_id=session_id)
    return target_id, session_id


def navigate_existing(
    connection: CdpConnection,
    session_id: str,
    url: str,
    ready_expression: str | None,
) -> None:
    event_index = connection.event_count()
    connection.call("Page.navigate", {"url": url}, session_id=session_id)
    connection.wait_for_event("Page.loadEventFired", session_id=session_id, since_index=event_index)
    await_ready(connection, session_id, ready_expression)
