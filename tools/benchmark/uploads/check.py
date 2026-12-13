"""Gate a chunked upload on progress inside the compiled Kyna handler."""
import http.client
import json
import os
import platform
import queue
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path


def lines(pipe):
    q = queue.Queue()
    def pump():
        for line in pipe:
            q.put(line.strip())
    threading.Thread(target=pump, daemon=True).start()
    return q


def frame(data):
    return f"{len(data):x}\r\n".encode() + data + b"\r\n"


def response(client, status):
    with http.client.HTTPResponse(client) as result:
        result.begin()
        assert result.status == status, result.status
        return result.read()


def check(port, signals, sizes):
    def connect(path):
        client = socket.create_connection(("127.0.0.1", port), timeout=5)
        client.sendall(f"POST /{path} HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n".encode())
        return client

    with connect("stop") as client:
        assert b"cancelled" in response(client, 400)
    with connect("upload") as client:
        client.sendall(frame(b""))
        assert json.loads(response(client, 200)) == [0, 0]
    samples = {}
    for size in sizes:
        data = bytes(range(256)) * (size // 256)
        checksum = 0
        for byte in data:
            checksum = (checksum * 31 + byte) % 1000000007
        rows = []
        for _ in range(8):
            with connect("upload") as client:
                start = time.perf_counter_ns()
                client.sendall(frame(data[:3]))
                assert signals.get(timeout=5) == "reading"
                first = time.perf_counter_ns()
                client.sendall(frame(data[3:]) + frame(b""))
                body = response(client, 200)
                end = time.perf_counter_ns()
                assert json.loads(body) == [size, checksum]
                rows.append([first-start, end-start])
        samples[size] = rows[1:]
    return samples


def measure(binary, sizes=(256, 131072, 1048576)):
    if not __debug__:
        raise RuntimeError("upload checks require Python assertions")
    env = {k: v for k, v in os.environ.items() if k not in ("KYNA_SERVER_PORT", "KYNA_SERVER_HOST")}
    with subprocess.Popen([Path(binary).resolve()], env=env, text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as server:
        try:
            line = lines(server.stderr).get(timeout=10)
            assert line.startswith("Listening on http://127.0.0.1:"), line
            return check(int(line.rsplit(":", 1)[1]), lines(server.stdout), sizes)
        finally:
            server.kill()


if __name__ == "__main__":
    print(json.dumps({"system": platform.system(), "arch": platform.machine(),
                      "firstAndTotalNs": measure(sys.argv[1])}, indent=2))
