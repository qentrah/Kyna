use serde_json::{json, Value as Data};
use stats_alloc::{Region, StatsAlloc, INSTRUMENTED_SYSTEM};
use std::alloc::System;
#[path = "../../../../crates/kyna-services/src/formats/decode.rs"]
mod decode;

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn main() {
    let shape =
        json!({"type":"object","fields":{"name":{"type":"str","minLength":1,"maxLength":2}}});
    let validator = decode::JsonValidator::prepare(&shape);
    for source in [r#"{"name":"é🙂"}"#, r#"{"name":""}"#] {
        let expected = decode::json_decode(source, &shape);
        for prepared in [false, true] {
            let region = Region::new(GLOBAL);
            for _ in 0..1000 {
                let result = if prepared {
                    validator.decode(source)
                } else {
                    decode::json_decode(source, &shape)
                };
                assert_eq!(result, expected);
            }
            let stats = region.change();
            println!(
                "valid={} prepared={prepared} allocations/op={} bytes/op={}",
                expected["ok"],
                stats.allocations / 1000,
                stats.bytes_allocated / 1000
            );
        }
    }
}
