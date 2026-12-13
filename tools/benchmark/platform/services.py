"""Disposable service fixtures. Never connect to a configured production database."""
from contextlib import contextmanager
import http.client
import json
import os
from pathlib import Path
import re
import secrets
import socket
import subprocess
import tempfile
import time


@contextmanager
def postgres():
    with tempfile.TemporaryDirectory(prefix="ky-db-", dir=None if os.name == "nt" else "/tmp") as directory:
        data = Path(directory) / "data"
        if os.name == "nt":
            password = secrets.token_hex(24)
            pwfile = Path(directory) / "password"
            pwfile.write_text(password)
            auth = ["--auth=scram-sha-256", "--pwfile", pwfile]
            with socket.socket() as sock:
                sock.bind(("127.0.0.1", 0))
                port = sock.getsockname()[1]
            options = f"-h 127.0.0.1 -p {port}"
            url = f"postgresql://kytest:{password}@127.0.0.1:{port}/postgres?sslmode=disable"
        else:
            auth = ["--auth-local=trust", "--auth-host=reject"]
            options = f"-h '' -k {directory}"
            url = f"postgresql://kytest@/postgres?host={directory}&sslmode=disable"
        subprocess.run(["initdb", "--no-locale", "--encoding=UTF8", "--username=kytest",
                        *auth, "-D", data],
                       check=True, stdout=subprocess.DEVNULL)
        control = ["pg_ctl", "-D", data, "-w"]
        try:
            subprocess.run([*control, "-o", options, "-l",
                            Path(directory) / "log", "start"], check=True)
            yield dict(os.environ, KYNA_TEST_DATABASE_URL=url)
        finally:
            if (data / "postmaster.pid").exists():
                subprocess.run([*control, "-m", "fast", "stop"], check=True)


def request(port, chunks=None):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        if chunks is None:
            conn.request("GET", "/health")
        else:
            conn.request("POST", "/upload", body=iter(chunks), encode_chunked=True)
        response = conn.getresponse()
        content = response.read()
        if response.status != 200:
            raise ValueError((response.status, content[:100]))
        if chunks is None:
            if json.loads(content) != {"status": "ok"}:
                raise ValueError("unexpected health response")
        elif content != b"".join(chunks):
            raise ValueError("incorrect chunked upload echo")
    finally:
        conn.close()


@contextmanager
def backend(ky, work):
    project = work / "backend"
    subprocess.run([ky, "create", project, "--template", "backend", "--no-git"], check=True)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    manifest = project / "kyna.toml"
    manifest.write_text(re.sub(r"(?m)^port = [0-9]+$", f"port = {port}", manifest.read_text(), count=1))
    routes = project / "src/routes/index.kyna"
    routes.write_text(routes.read_text().replace("# ky:routes", 'app.post("/upload", upload);')
                      + '\nfn upload(req: any): any { return http.response(req.body); }\n')
    server = subprocess.Popen([ky, "serve", "--quiet"], cwd=project, stdout=subprocess.DEVNULL,
                              start_new_session=True)
    try:
        deadline = time.monotonic() + 300
        while True:
            if server.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("backend failed to start")
            try:
                request(port)
                break
            except ConnectionRefusedError:
                time.sleep(.05)
        yield port
    finally:
        import signal
        try:
            os.killpg(server.pid, signal.SIGTERM)
            server.wait(timeout=5)
        except ProcessLookupError:
            server.wait()
        except subprocess.TimeoutExpired:
            os.killpg(server.pid, signal.SIGKILL)
            server.wait()


def verify_body_limit(port):
    """Test the declared size limit on this disposable loopback fixture."""
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        conn.request("POST", "/upload", headers={"Content-Length": str(1024 * 1024 + 1)})
        response = conn.getresponse()
        if response.status != 413:
            raise ValueError(f"expected HTTP 413, received {response.status}")
        response.read()
    finally:
        conn.close()
