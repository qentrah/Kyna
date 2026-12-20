#!/usr/bin/env python3
"""Compile network examples and run deterministic network checkpoints."""

from __future__ import annotations

import argparse
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


EXPECTED_OUTPUT = {
    "caught_transport_error.kyna": "caught network KNET2001 true\n",
    "checkpoints.kyna": "checkpoints 200 3 Ada\n",
    "fetch_result.kyna": "safe fetch 200 true\nsafe failure KNET2001 true\n",
    "json_field_presence.kyna": (
        "name omitted\nname is null\nname is Ada\nname must be a string or null\n"
    ),
    "response_text.kyna": "text response 200 114 Grace\n",
}

REQUIRED_SNIPPETS = {
    "api_key_header.kyna": ["X-API-Key", "processEnv", "catch"],
    "bearer_authorization.kyna": ["Authorization", "Bearer ", "processEnv", "catch"],
    "cookies_and_csrf.kyna": ["Cookie", "X-CSRF-Token", "catch"],
    "fetch_result.kyna": ["http.tryFetch", "fetchResult", ".error.code"],
    "http_status_error.kyna": ["response.ok", "response.status", "catch"],
    "post_json.kyna": ['method: "POST"', "jsonStringify", "Content-Type", "catch"],
    "query_parameters.kyna": ["?latitude=", "timeout", "catch"],
}

DECODE_OUTPUT = """\
json.decode malformed_json 2 12
json.decode type_mismatch $ object array
json.decode type_mismatch users[0].name str int
json.decode missing_field users[0].name str missing
json.decode null_not_allowed users[0].name str null
json.decode missing_field users[0].alias str missing
json.decode null_not_allowed users[0].handle str null
decoded Ada true false false
decoded Ada true false true
nickname is null true
json.decode type_mismatch users[0].nickname str int
json.decode invalid_shape $[]
"""


def invoke(binary: pathlib.Path, command: str, source: pathlib.Path):
    return subprocess.run(
        [str(binary), command, str(source), "--no-color"],
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )


def verify_json_decode(
    binary: pathlib.Path, source: pathlib.Path, env: dict[str, str], port: int
) -> None:
    env = env.copy()
    env.pop("KYNA_DECODE_URL", None)
    cases = [
        ("local", env, DECODE_OUTPUT),
        (
            "HTTP 200",
            dict(env, KYNA_DECODE_URL=f"http://127.0.0.1:{port}/unusable"),
            "HTTP 200\njson.decode type_mismatch users[0].name str int\n",
        ),
    ]
    with tempfile.TemporaryDirectory() as directory:
        executable = pathlib.Path(directory) / ("decode.exe" if os.name == "nt" else "decode")
        subprocess.run(
            [str(binary), "build", str(source), "-o", str(executable), "--no-color"],
            check=True,
            env=env,
        )
        for case, case_env, expected in cases:
            result = subprocess.run(
                [str(executable)], env=case_env, capture_output=True, text=True, timeout=10
            )
            if result.returncode != 0 or result.stdout != expected or result.stderr:
                raise SystemExit(
                    f"json.decode {case}: exit {result.returncode}, "
                    f"expected={expected!r}, stdout={result.stdout!r}, stderr={result.stderr!r}"
                )
            print(f"json.decode {case}: verified")


def verify_http_request(binary: pathlib.Path, source: pathlib.Path, env: dict[str, str]) -> None:
    expected = (
        'GET 200 true application/json {"name":"Ada"} Ada true\n'
        'POST 201 true application/json {"name":"Kyna"} Kyna true\n'
        'GET 404 false application/json {"name":"missing"} missing true\n'
        'GET 503 false application/json {"name":"unavailable"} unavailable true\n'
        'http.request timeout KNET2001 true\n'
        'http.request transport KNET2001 true\n'
        'http.request invalid_request KNET1003 true\n'
    )
    with tempfile.TemporaryDirectory() as directory:
        executable = pathlib.Path(directory) / ("request.exe" if os.name == "nt" else "request")
        subprocess.run(
            [str(binary), "build", str(source), "-o", str(executable), "--no-color"],
            check=True,
            env=env,
        )
        for mode, command, feed in (
            ("native", [str(executable)], None),
            (
                "REPL",
                [str(binary), "repl", "--no-interactive", "--no-color"],
                source.read_text(encoding="utf-8") + "\n:quit\n",
            ),
        ):
            result = subprocess.run(
                command, input=feed, env=env, capture_output=True, text=True, timeout=15
            )
            stdout = result.stdout
            if mode == "REPL":
                stdout = stdout.partition("\n")[2].replace(">> ", "").replace(".. ", "")
            if result.returncode != 0 or stdout != expected or result.stderr:
                raise SystemExit(
                    f"http.request {mode}: exit {result.returncode}, "
                    f"expected={expected!r}, stdout={result.stdout!r}, stderr={result.stderr!r}"
                )
            print(f"http.request {mode}: verified")


def verify_call_outcomes(
    binary: pathlib.Path,
    source: pathlib.Path,
    decode_source: pathlib.Path | None = None,
    request_source: pathlib.Path | None = None,
) -> None:
    release_timeout = threading.Event()

    class Fixture(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/timeout":
                release_timeout.wait()
                return
            if self.path == "/closed":
                return
            status, body = {
                "/user": (200, b'{"name":"Ada"}'),
                "/missing": (404, b'{"message":"Not found"}'),
                "/missing-item": (404, b'{"name":"missing"}'),
                "/unavailable": (503, b'{"name":"unavailable"}'),
                "/malformed": (200, b'{"name":'),
                "/unusable": (200, b'{"users":[{"alias":null,"name":7}]}'),
            }[self.path]
            self.reply(status, body)

        def do_POST(self):
            if (
                self.path != "/items"
                or self.headers.get("Content-Type") != "application/json"
                or self.headers.get("X-Kyna") != "fixture"
            ):
                self.send_error(400)
                return
            body = self.rfile.read(int(self.headers["Content-Length"]))
            if body != b'{"name":"Kyna"}':
                self.send_error(400)
                return
            self.reply(201, body)

        def reply(self, status, body):
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format, *args):
            pass

    env = os.environ.copy()
    ignored_env = {"http_proxy", "https_proxy", "all_proxy", "kyna_diagnostic_format"}
    for key in list(env):
        if key.lower() in ignored_env:
            del env[key]
    env["CARGO_NET_OFFLINE"] = "true"

    cases = [
        ("checked", "user", "Ada", None),
        ("checked", "missing", "user absent", None),
        ("checked", "timeout", "transport KNET2001", None),
        ("checked", "malformed", "decode K5100", None),
        ("unchecked", "user", "Ada", None),
        ("unchecked", "missing", "", "KRT2002"),
        ("unchecked", "timeout", "", "KNET2001"),
        ("unchecked", "malformed", "", "K5100"),
        ("discarded", "missing", "continued", None),
        ("discarded", "timeout", "continued", None),
    ]
    with tempfile.TemporaryDirectory() as directory:
        executable = pathlib.Path(directory) / ("outcomes.exe" if os.name == "nt" else "outcomes")
        subprocess.run(
            [str(binary), "build", str(source), "-o", str(executable), "--no-color"],
            check=True,
            env=env,
        )
        with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
            worker = threading.Thread(target=server.serve_forever)
            worker.start()
            try:
                for mode, path, stdout, code in cases:
                    result = subprocess.run(
                        [str(executable)],
                        env=dict(
                            env,
                            KYNA_OUTCOME_URL=f"http://127.0.0.1:{server.server_port}/{path}",
                            KYNA_OUTCOME_MODE=mode,
                        ),
                        capture_output=True,
                        text=True,
                        timeout=10,
                    )
                    expected_output = f"{stdout}\n" if stdout else ""
                    diagnostic = result.stderr.splitlines()[0] if result.stderr else ""
                    matches_error = diagnostic.startswith(f"{code}:") if code else not diagnostic
                    timeout_case = code == "KNET2001" and path == "timeout"
                    if (
                        result.returncode != (1 if code else 0)
                        or result.stdout != expected_output
                        or not matches_error
                        or (timeout_case and "timeout" not in diagnostic.lower())
                    ):
                        raise SystemExit(
                            f"{mode} /{path}: exit {result.returncode}, "
                            f"stdout={result.stdout!r}, stderr={result.stderr!r}"
                        )
                    print(f"{mode} /{path} (exit {result.returncode}): {stdout or diagnostic}")
                if decode_source is not None:
                    verify_json_decode(binary, decode_source, env, server.server_port)
                if request_source is not None:
                    verify_http_request(
                        binary,
                        request_source,
                        dict(env, KYNA_REQUEST_BASE_URL=f"http://127.0.0.1:{server.server_port}"),
                    )
            finally:
                release_timeout.set()
                server.shutdown()
                worker.join()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("examples", type=pathlib.Path)
    parser.add_argument("--outcomes-only", action="store_true")
    args = parser.parse_args()
    binary = args.binary.resolve()
    examples = args.examples.resolve()
    if args.outcomes_only:
        verify_call_outcomes(binary, examples / "call_outcomes.kyna")
        return 0
    failures: list[str] = []
    sources = sorted(examples.glob("*.kyna"))

    for source in sources:
        for command in ("check", "tokens", "ast", "hir", "mir"):
            result = invoke(binary, command, source)
            if result.returncode != 0:
                failures.append(
                    f"{source.name}: {command} exited {result.returncode}: {result.stderr.strip()}"
                )

    for name, snippets in REQUIRED_SNIPPETS.items():
        source = examples / name
        if not source.is_file():
            failures.append(f"missing network example: {name}")
            continue
        contents = source.read_text()
        for snippet in snippets:
            if snippet not in contents:
                failures.append(f"{name}: missing network checkpoint {snippet!r}")

    for name, expected in EXPECTED_OUTPUT.items():
        result = invoke(binary, "run", examples / name)
        if result.returncode != 0:
            failures.append(f"{name}: run exited {result.returncode}: {result.stderr.strip()}")
        elif result.stdout != expected:
            failures.append(
                f"{name}: output mismatch; expected={expected!r}, actual={result.stdout!r}"
            )

    if failures:
        print("Kyna network-example verification failed:", file=sys.stderr)
        for failure in failures:
            print(f"  {failure}", file=sys.stderr)
        return 1

    print(
        f"compiled {len(sources)} network examples through native MIR; "
        f"ran {len(EXPECTED_OUTPUT)} deterministic checkpoints"
    )
    verify_call_outcomes(
        binary,
        examples / "call_outcomes.kyna",
        examples / "json_decode.kyna",
        examples / "http_request.kyna",
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
