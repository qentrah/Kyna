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

## Cost of small reads

[Issue #78](https://github.com/qentrah/Kyna/issues/78) introduced incremental reads. Previously the decoder shifted all unread bytes after each read. It now advances a cursor and compacts the unread suffix only when the socket supplies more input. The Kyna handler and request size limit are unchanged.

[Raw Apple M4 results](read-m4.json) compare the same 128 KiB binary upload with two read sizes. Each column uses six server processes per size, alternating build order. Each process discards one warmup and reports seven transfers. The summary uses the median of the six process medians. The timer includes the progress signal, the checksum loop and the complete HTTP response.

| Maximum bytes per read | Before | Cursor |
|---:|---:|---:|
| 1 | 20.477 ms | 14.548 ms |
| 4,096 | 0.853 ms | 0.849 ms |

Every paired process median was lower with single-byte reads. The 4 KiB results overlap. This is a short-read optimization. Both servers still process handlers serially.

Build the two variants with the CLI from `be042d6` and the CLI containing the cursor change. Set `BEFORE` and `AFTER` to the two executable paths. Use the same Cargo profile and host.

```sh
mkdir -p target/upload
sed 's/read(4096)/read(1)/' tools/benchmark/uploads/server.ky >target/upload/one.ky
build_upload_pair() {
    "$1" build target/upload/one.ky -o "target/upload/$2-1"
    "$1" build tools/benchmark/uploads/server.ky -o "target/upload/$2-4096"
}
build_upload_pair "$BEFORE" before
build_upload_pair "$AFTER" after
python3 tools/benchmark/uploads/compare.py \
    --read-1 target/upload/before-1 target/upload/after-1 \
    --read-4096 target/upload/before-4096 target/upload/after-4096
```
