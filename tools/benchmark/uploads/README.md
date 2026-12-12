# Incremental upload check

```sh
ky build tools/benchmark/uploads/server.ky -o upload
python3 tools/benchmark/uploads/check.py ./upload
```

The Python client sends three bytes and waits up to five seconds for the compiled Kyna handler to signal progress. Only then does it send the rest, including non-UTF-8 bytes. It validates the count and an order-sensitive checksum, tests empty input and cancels a separate request without sending the final chunk.

[Apple M4 loopback samples](m4.json) report nanoseconds from the first chunk to the progress signal and to the complete response. These include the pipe, Python scheduling, socket I/O and Kyna checksum. Each size has seven trials after one discarded warmup.

| Bytes | Median first signal (ns) | Median total (ns) |
|---:|---:|---:|
| 256 | 47,042 | 187,000 |
| 131,072 | 52,500 | 1,364,584 |
| 1,048,576 | 34,291 | 5,446,875 |
