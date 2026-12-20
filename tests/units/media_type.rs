mod unit;
use unit::for_key;
#[test]
fn last_extension_wins() {
    assert_eq!(for_key("/a.b/module.WASM"), "application/wasm");
    assert_eq!(for_key("index.HTM"), "text/html; charset=utf-8");
    assert_eq!(for_key("lib.mjs"), for_key("lib.js"));
}
#[test]
fn binary_default() {
    for key in ["/no-extension", "/a.", "/a.json.xyz", "/🙂"] {
        assert_eq!(for_key(key), "application/octet-stream");
    }
}
#[cfg(not(test))]
fn main() {
    measure("Wasm extension", 100000, 16, || {
        for_key(std::hint::black_box("/app/game.WASM")).len()
    });
}
#[cfg(not(test))]
include!("measure.rs");
