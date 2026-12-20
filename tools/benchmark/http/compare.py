"""Run matched loopback HTTP batches against prebuilt executables."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import socket
import statistics
import subprocess
import time

if os.name == "posix":
    import resource


def batch(command, client, route, clients, count, keep):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(os.environ, KYNA_SERVER_HOST="127.0.0.1", KYNA_SERVER_PORT=str(port))
    server = subprocess.Popen(command, env=env)
    try:
        deadline = time.monotonic() + 10
        while True:
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=1):
                    break
            except ConnectionRefusedError:
                if server.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError(f"Server failed to start: {command}")
                time.sleep(.01)
        result = json.loads(subprocess.check_output(
            [client, "-route", route, "-clients", str(clients), "-count", str(count), f"-keep={str(keep).lower()}"],
            env=env, timeout=60))
    finally:
        # The load client has been reaped. Only the server is still a child.
        if os.name == "posix":
            before = resource.getrusage(resource.RUSAGE_CHILDREN)
        server.terminate()
        server.wait(timeout=5)
    if os.name == "posix":
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        result["server_cpu_ms"] = 1000 * (
            after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime
        )
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("kyna", "go", "rust", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--keep", action="store_true", help="reuse HTTP connections")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--rounds", type=int, default=8)
    parser.add_argument("--count", type=int, default=500)
    parser.add_argument("--clients", type=int, nargs="+", default=[1, 8],
                        help="client counts to measure (default 1 8)")
    args = parser.parse_args()
    if args.rounds < 1 or min(args.clients) < 1 or max(args.clients) > min(80, args.count):
        parser.error("Use at least one round and 1–80 clients with at least one request each.")
    servers = {"Kyna": [args.kyna], "Go": [args.go, "-serve"], "Rust": [args.rust]}
    if args.baseline:
        servers["Baseline"] = [args.baseline]
    hashes = {key: hashlib.sha256(cmd[0].read_bytes()).hexdigest() for key, cmd in servers.items()}
    samples = []
    for route in ("health", "echo"):
        for clients in args.clients:
            order = list(servers)
            for _ in range(args.rounds):
                for name in order:
                    # Pace fresh connections to limit accumulated TIME_WAIT sockets.
                    time.sleep(.25)
                    result = batch(servers[name], args.go, route, clients, args.count, args.keep)
                    samples.append(dict(server=name, route=route, clients=clients, **result))
                order = order[1:] + order[:1]
            for name in servers:
                rows = [
                    sample for sample in samples
                    if sample["server"] == name and sample["route"] == route
                    and sample["clients"] == clients
                ]
                rate = statistics.median(row["rps"] for row in rows)
                latency = statistics.median(row["p95_us"] for row in rows)
                print(route, clients, name, f"{rate:.1f} req/s, p95 {latency:.1f} µs", flush=True)
    args.output.write_text(json.dumps(dict(keep_alive=args.keep, sha256=hashes, samples=samples), indent=2) + "\n")


if __name__ == "__main__":
    main()
