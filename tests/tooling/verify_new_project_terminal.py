#!/usr/bin/env python3
"""Exercise the interactive project wizard through a pseudo-terminal."""

from __future__ import annotations

import os
import pathlib
import select
import signal
import sys
import tempfile
import time


def require(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def main() -> int:
    if os.name == "nt":
        print("ky new terminal verification skipped on Windows")
        return 0

    cli = pathlib.Path(sys.argv[1]).resolve()
    run_wizard(cli, ["new"], b"hello-professional\r\r", "hello-professional", "run")
    run_wizard(cli, ["create", "api"], b"unknown\r2\r", "api", "dev")
    print("ky new and create terminal verification passed")
    return 0


def run_wizard(cli: pathlib.Path, args: list[str], answers: bytes, name: str, command: str) -> None:
    import pty

    with tempfile.TemporaryDirectory(prefix="ky-new-") as temporary:
        root = pathlib.Path(temporary)
        pid, terminal = pty.fork()
        if pid == 0:
            os.chdir(root)
            os.execv(str(cli), [str(cli), *args, "--no-git"])

        captured = bytearray()

        def drain(duration: float) -> None:
            deadline = time.monotonic() + duration
            while time.monotonic() < deadline:
                readable, _, _ = select.select([terminal], [], [], 0.05)
                if not readable:
                    continue
                try:
                    chunk = os.read(terminal, 65536)
                except OSError:
                    return
                if not chunk:
                    return
                captured.extend(chunk)

        try:
            drain(0.6)
            os.write(terminal, answers)

            deadline = time.monotonic() + 8
            status = None
            while time.monotonic() < deadline:
                drain(0.1)
                completed, candidate = os.waitpid(pid, os.WNOHANG)
                if completed == pid:
                    status = candidate
                    break
            if status is None:
                os.kill(pid, signal.SIGTERM)
                os.waitpid(pid, 0)
                raise AssertionError("ky new wizard did not finish")
        finally:
            os.close(terminal)

        rendered = captured.decode("utf-8", errors="replace")
        project = root / name
        require(os.waitstatus_to_exitcode(status) == 0, rendered[-3000:])
        require((project / "kyna.toml").is_file(), "wizard did not create the manifest")
        require((project / "src/main.kyna").is_file(), "wizard did not create the entry file")
        require(f"Created {name}" in rendered, "creation summary was not rendered")
        require(f"ky {command}" in rendered, "next-step command was not rendered")

        if args[0] == "create":
            require("Choose 1 for minimal" in rendered, "invalid selection did not retry")
            require((project / "kyna.lock").is_file(), "missing dependency lock")


if __name__ == "__main__":
    raise SystemExit(main())
