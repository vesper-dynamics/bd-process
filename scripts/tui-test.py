"""Exercise the real Linux screen without persisting process names or terminal output."""
import fcntl
import os
from pathlib import Path
import pty
import re
import select
import signal
import struct
import sys
import tempfile
import termios
import time

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target")).resolve()
EXE = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else TARGET / "debug/bdprocess"
ENTER, LEAVE = b"\x1b[?1049h", b"\x1b[?1049l"


def exercise(home, *, mono=False):
    reader, writer = os.pipe()
    pid, fd = pty.fork()
    if not pid:
        os.close(reader)
        os.dup2(writer, 1)
        os.chdir(home)
        env = dict(HOME=home, TERM="xterm-256color")
        if mono:
            env["NO_COLOR"] = "1"
        os.execve(EXE, [str(EXE), "tui", "--interval", "250", "--paused"], env)
    os.close(writer)

    def resize(w, h):
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", h, w, 0, 0))

    def check(wanted, keys=b""):
        if keys:
            os.write(fd, keys)
        deadline = time.monotonic() + 4
        result = b""
        while time.monotonic() < deadline:
            if select.select([fd], [], [], .1)[0]:
                result += os.read(fd, 65536)
                if mono:
                    assert b"38;5;" not in result and b"48;5;" not in result
                if wanted in re.sub(rb"\x1b\[[\d;]*m", b"", result):
                    return result
        raise AssertionError(f"expected frame containing {wanted!r}")

    def wait(stopped=False):
        deadline = time.monotonic() + 4
        while time.monotonic() < deadline:
            who, status = os.waitpid(pid, os.WNOHANG | os.WUNTRACED)
            if who:
                if stopped:
                    assert os.WIFSTOPPED(status)
                    return
                return os.waitstatus_to_exitcode(status)
            time.sleep(.02)
        raise AssertionError("missing process state change")

    try:
        resize(110, 26)
        first = check(b"Selection")
        assert b"read only" in first and b"Processes" in first
        assert b"Paused" in first and ENTER in first
        assert not termios.tcgetattr(fd)[3] & termios.ICANON
        if mono:
            assert b"mono" in first
            # An interrupted bracketed paste must not delay cleanup indefinitely.
            os.write(fd, b"\x1b[200~q")
            time.sleep(.1)
            os.kill(pid, signal.SIGTERM)
            check(LEAVE)
            expected = 143
        else:
            check(b"Navigation", b"?")
            check(b"Filter kernel", b"\x1b")
            check(b"sort  PID", b"s")
            check(b"aurora", b"t")
            check(b"Fuzzy search", b"/")
            check(b"No matching processes", b"\x1b[200~zzqzzqzzqzzqzzqzzq\x1b[201~")
            check(b"single line", b"\x1b[200~q\r\x1b[201~")
            check(b"^bdprocess$", b"\x15^bdprocess$")
            check(b"Process   bdprocess", b"\r\r")
            check(b"/ find", b"\r")
            check(b"#2", b"r")
            resize(50, 12)
            check(b"bdprocess")
            resize(24, 6)
            check(b"Resize")
            resize(98, 18)
            check(b"Filter")
            check(LEAVE, b"\x1a")
            wait(stopped=True)
            assert termios.tcgetattr(fd)[3] & termios.ICANON
            os.kill(pid, signal.SIGCONT)
            check(ENTER)
            check(b"Live", b" ")
            check(b"#4")
            check(LEAVE, b"q")
            expected = 0
        code = wait()
        pid = 0
        assert code == expected and termios.tcgetattr(fd)[3] & termios.ICANON
        assert os.read(reader, 1) == b""
    finally:
        os.close(fd)
        os.close(reader)
        if pid:
            try:
                os.kill(pid, signal.SIGKILL)
                os.waitpid(pid, 0)
            except (ProcessLookupError, ChildProcessError):
                pass


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        exercise(home)
        exercise(home, mono=True)
    print("PASS   bdprocess PTY · search, paste, resize, timing, suspend, termination, mono and clean stdout")
