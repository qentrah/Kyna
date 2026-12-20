# Repeated JSON validation

Run from the repository root.

```sh
target/debug/ky run tools/benchmark/json_validator/compare.ky
cargo run --locked --release --manifest-path tools/benchmark/json_validator/Cargo.toml
```

The Kyna fixture checks 10,000 outcomes per batch. It prints prepared mode, expected validity and elapsed nanoseconds. Discard the first four warmup rows. The remaining ten samples per case alternate mode order. Each call includes the host bridge and inspection of the name or error. The one-time prepare call is outside the timer.

| Apple M4 median | One-shot | Prepared |
|---|---:|---:|
| Valid Unicode name | 1,274 ns | 708 ns |
| Empty name rejected | 1,969 ns | 1,405 ns |

[Raw samples](m4.txt) are specific to this one-field shape. The separate Rust runner compiles the same decoder source with stats_alloc. Across 1,000 calls per case it recorded 14 versus 11 allocations per valid call and 30 versus 27 per invalid call. This counts service allocations only. It excludes Kyna value conversion, preparation and the CLI.

## Checked success fields

For [#71](https://github.com/qentrah/Kyna/issues/71), bind a direct `json.decode` call with an inline literal schema to a `const`. Inside `if (result.ok)`, fields follow the declared schema, including optional and nullable reads. Misspelled fields are rejected at the identifier.

```kyna
const result = json.decode("{\"name\":\"Ada\"}", {"type":"object",fields:{name:{"type":"str"}}});
if (result.ok) {
    const name: str = result.value.name;
    print(name);
} else {
    print(result.error.kind);
}
```

Computed schemas, prepared validators, mutable bindings and compound guards retain dynamic access. Decode errors still come from the service at runtime.
