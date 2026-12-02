# Managed values and cycle collection

Kyna uses reference-counted runtime values. Arrays, objects, closures, bound methods and captured variables can form cycles. The runtime tracks their relationships using weak references. Collection subtracts incoming managed edges from strong-reference counts to identify external roots, walks reachable objects, and clears internal edges of unreachable nodes. Borrowed host callbacks retain their managed values across calls.

`collectGarbage()` requests a collection. Runtime tests live alongside the collector in `crates/kyna-runtime`.
