"""Bounded loopback clients and an independent two-request scheduling probe."""
from concurrent.futures import ThreadPoolExecutor
from queue import Queue
import math
import threading
import time


class Gates:
    def __init__(self):
        self.available = Queue()
        self.entered = [threading.Event(), threading.Event()]
        self.release = [threading.Event(), threading.Event()]
        self.wait_ms = [None, None]
        for i in range(2):
            self.available.put(i)

    def hold(self):
        i = self.available.get_nowait()
        start = time.perf_counter()
        self.entered[i].set()
        if not self.release[i].wait(3):
            raise TimeoutError("gate release")
        self.wait_ms[i] = (time.perf_counter() - start) * 1000


def probe(upstream, get):
    gates = Gates()
    upstream.gates = gates
    with ThreadPoolExecutor(max_workers=3) as pool:
        try:
            first = pool.submit(get, "/plain", upstream.plain_body)
            if not gates.entered[0].wait(2):
                raise TimeoutError("first upstream request")
            start = time.perf_counter()
            second = pool.submit(get, "/plain", upstream.plain_body)
            health = pool.submit(get, "/health", b"ready")
            # Never require a sequential implementation to complete out of order.
            time.sleep(max(0, start + .05 - time.perf_counter()))
            concurrent = gates.entered[1].is_set()
            gates.release[1].set()
            time.sleep(max(0, start + .10 - time.perf_counter()))
            early = second.done()
            responsive = health.done()
            gates.release[0].set()
            first.result()
            second.result()
            return dict(health_ms=health.result()*1000, upstream_wait_ms=gates.wait_ms,
                        concurrent=concurrent, second_finished_first=early,
                        health_before_release=responsive)
        finally:
            for gate in gates.release:
                gate.set()
            upstream.gates = None


def load(get, path, expected, clients, count, upstream):
    if count % clients:
        raise ValueError("request count must divide evenly across clients")
    with ThreadPoolExecutor(max_workers=clients) as pool:
        def batch(n):
            return [get(path, expected) for _ in range(n)]
        list(pool.map(batch, [20]*clients))
        accepted = upstream.accepted
        start = time.perf_counter()
        samples = sorted(t for row in pool.map(batch, [count//clients]*clients) for t in row)
        elapsed = time.perf_counter() - start
        opened = upstream.accepted - accepted
        if opened > (clients-1 if path == "/plain" else 0):
            raise RuntimeError(f"upstream reuse failed: {opened} new connections")
        return dict(rps=count/elapsed, p95_ms=1000*samples[math.ceil(.95*count)-1],
                    p99_ms=1000*samples[math.ceil(.99*count)-1], elapsed_ms=1000*elapsed,
                    new_connections=opened, failures=0)
