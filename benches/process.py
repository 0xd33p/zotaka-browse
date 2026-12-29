import fcntl
import os
import signal
import time


def _move_high(fd: int, minimum: int = 20) -> int:
    moved = fcntl.fcntl(fd, fcntl.F_DUPFD_CLOEXEC, minimum)
    os.close(fd)
    return moved


class PipeProcess:
    def __init__(self, pid: int, write_fd: int, read_fd: int):
        self.pid = pid
        self.write_fd = write_fd
        self.read_fd = read_fd
        self._reaped = False

    def kill_group(self, sig: int = signal.SIGKILL) -> None:
        try:
            os.killpg(self.pid, sig)
        except ProcessLookupError:
            pass
        except PermissionError:
            pass

    def reap(self, timeout: float = 2.0) -> None:
        if self._reaped:
            return
        deadline = time.monotonic() + timeout
        while True:
            try:
                reaped, _ = os.waitpid(self.pid, os.WNOHANG)
            except ChildProcessError:
                self._reaped = True
                return
            if reaped == self.pid:
                self._reaped = True
                return
            if time.monotonic() >= deadline:
                self.kill_group(signal.SIGKILL)
                deadline = time.monotonic() + timeout
            time.sleep(0.002)


def spawn_pipe_process(argv: list[str], env: dict | None = None) -> PipeProcess:
    p2c_r, p2c_w = os.pipe()
    c2p_r, c2p_w = os.pipe()
    p2c_r = _move_high(p2c_r)
    p2c_w = _move_high(p2c_w)
    c2p_r = _move_high(c2p_r)
    c2p_w = _move_high(c2p_w)
    file_actions = [
        (os.POSIX_SPAWN_DUP2, p2c_r, 3),
        (os.POSIX_SPAWN_DUP2, c2p_w, 4),
        (os.POSIX_SPAWN_OPEN, 1, os.devnull, os.O_WRONLY, 0),
        (os.POSIX_SPAWN_OPEN, 2, os.devnull, os.O_WRONLY, 0),
    ]
    child_env = dict(os.environ if env is None else env)
    pid = os.posix_spawn(
        argv[0],
        argv,
        child_env,
        file_actions=file_actions,
        setsid=True,
    )
    os.close(p2c_r)
    os.close(c2p_w)
    return PipeProcess(pid, p2c_w, c2p_r)


def kill_process_group(pid: int, sig: int = signal.SIGKILL) -> None:
    try:
        os.killpg(pid, sig)
    except ProcessLookupError:
        pass
    except PermissionError:
        pass
