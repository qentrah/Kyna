use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

const TARGET: &str = "wasm32-unknown-unknown";

fn build(root: &Path, names: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ky"));
    cmd.current_dir(root).args([
        "build", "main.ky", "--json", "--target", TARGET, "-o", "lib.wasm",
    ]);
    for name in names {
        cmd.args(["--export", name]);
    }
    cmd
}

#[test]
fn reject_invalid_abi_and_host_operations_before_publishing() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("lib.wasm");
    fs::write(&file, "keep").unwrap();
    let pure = "fn value(): int {return 1;}";
    for (text, names, expected) in [
        (
            r#"fn missing():int {return textFind("Az","B");}"#,
            vec!["missing"],
            "KSEM1507",
        ),
        ("fn request():void {route=2.0;} var route=0.0; fn test():float {request();return route;}",vec!["test"],"KSEM1105"),
        (pure, vec![], "KWASM1001"),
        (pure, vec!["unknown"], "KWASM1001"),
        (pure, vec!["value", "value"], "KWASM1001"),
        ("fn memory(): int {return 0;}", vec!["memory"], "KWASM1001"),
        (
            "fn value(x: array<int>): int { return len(x); }",
            vec!["value"],
            "KWASM1001",
        ),
        (
            "fn value(): array<int> {return [1];}",
            vec!["value"],
            "KWASM1001",
        ),
        (
            "fn value(): int {return 1;}\nfn unused(): int {return len(readFile(\"x\"));}",
            vec!["value"],
            "KWASM1002",
        ),
        (
            "fn value(): void { if (true) { print(1); } }",
            vec!["value"],
            "KWASM1002",
        ),
    ] {
        fs::write(dir.path().join("main.ky"), text).unwrap();
        let output = build(dir.path(), &names).output().unwrap();
        assert!(!output.status.success(), "{output:?}");
        let json: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let d = &json["diagnostics"][0];
        assert_eq!(d["code"], expected, "{d}");
        assert!(d["file"].as_str().unwrap().ends_with("main.ky"));
        if text.contains("readFile") {
            assert_eq!(d["range"]["start"]["line"], 2);
        }
        if text.contains("x: array<int>") {
            assert_eq!(d["range"]["bytes"]["start"], 3);
        }
        assert_eq!(fs::read(&file).unwrap(), b"keep");
    }
}

#[test]
fn respect_module_boundaries_and_preserve_source_files() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let library = "export fn twice(x: int): int {return x * 2;}";
    fs::write(root.join("dep.ky"), library).unwrap();
    fs::write(
        root.join("main.ky"),
        r#"import { twice } from "./dep.ky"; fn run(): int {return twice(3);}"#,
    )
    .unwrap();
    let output = build(root, &["twice"]).output().unwrap();
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("KWASM1001"),
        "{output:?}"
    );
    let output = build(root, &["run"])
        .args(["-o", "dep.ky"])
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(root.join("dep.ky")).unwrap(), library);
    fs::write(
        root.join("dep.ky"),
        "export fn twice(x: int): int {print(x);return x * 2;}",
    )
    .unwrap();
    let output = build(root, &["run"]).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    let d = &json["diagnostics"][0];
    assert_eq!(d["code"], "KWASM1002", "{d}");
    assert!(d["file"].as_str().unwrap().ends_with("dep.ky"), "{d}");
}

#[test]
fn wasm_scalar_abi_and_per_instance_state() {
    let libdir = Command::new("rustc")
        .args(["--target", TARGET, "--print", "target-libdir"])
        .output()
        .unwrap();
    if !Path::new(String::from_utf8_lossy(&libdir.stdout).trim()).is_dir() {
        eprintln!("install the {TARGET} Rust stdlib to exercise WebAssembly execution");
        return;
    }
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("dep.ky"),
        "export fn twice(x: int): int {return x * 2;}",
    )
    .unwrap();
    fs::write(
        root.join("main.ky"),
        r#"import { twice } from "./dep.ky";
        intf Filter {include:array<int>;group?:int;}
        fn emptyFilter():int {var p:Filter={include:[]};return len(p.include);}
        intf Params {limit:int;group?:int;}
        fn slot(p:Params):int {var g=p.group;if(g==null){return 0;}return g;}
        fn omitted():int {var p:Params={limit:1};return slot(p);}
        fn present():int {return slot({limit:1,group:42});}
        var route=0.0;
        fn request():void {route=2.0;}
        fn readRoute():float {return route;}
        var total = 7;
        fn add(x: int): int { total = total + twice(x); return total; }
        fn flip(x: bool): bool { return !x; }
        fn half(x: float): float {return x * 0.5;}
        fn sine(x: float): float {return math.sin(x);}
        fn cosine(x: float): float {return math.cos(x);}
        fn limit(x: float, lo: float, hi: float): float {return math.clamp(x,lo,hi);}
        fn exact(x: int): int {return math.clamp(x,0,9007199254740993);}
        fn heading(y:float,x:float):float{return math.atan2(y,x);}
        fn exponential(x:float):float{return math.exp(x);}
        fn angle(x:float):float{return math.acos(x);}
        fn down(x:float):float{return math.floor(x);}
        fn magnitude(x:float):float{return math.abs(x);}
        fn larger(x:float,y:float):float{return math.max(x,y);}
        fn positive(x:int):int{return math.max(math.abs(x),0);}
        fn guarded(i:int):int {
            var c=textSlice(" !B",i,i+1);
            if (!textContains(" !",c)) {return -1;}
            return textFind(" !",c)+32;
        }
        fn readScalar(i:int):int {return text.codePointAt("A🙂ة",i);}
        fn roundTrip(n:int):int {return text.codePointAt(text.fromCodePoint(n),0);}
        fn scalarLen(n:int):int {return len(text.fromCodePoint(n));}
        fn matchesName(a:int,b:int):bool {
            return text.fromCodePoint(a)+text.fromCodePoint(b)=="A🙂";
        }
        fn clear(): void {total = 0;}"#,
    )
    .unwrap();
    let exports = [
        "add",
        "flip",
        "half",
        "clear",
        "sine",
        "cosine",
        "limit",
        "exact",
        "heading",
        "exponential",
        "angle",
        "down",
        "magnitude",
        "larger",
        "positive",
        "request",
        "readRoute",
        "emptyFilter",
        "omitted",
        "present",
        "guarded",
        "readScalar",
        "roundTrip",
        "scalarLen",
        "matchesName",
    ];
    let output = build(root, &exports).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(fs::read(root.join("lib.wasm"))
        .unwrap()
        .starts_with(b"\0asm"));
    let first = fs::read(root.join("lib.wasm")).unwrap();
    let repeated = build(root, &exports).output().unwrap();
    assert!(repeated.status.success(), "{repeated:?}");
    assert!(
        first == fs::read(root.join("lib.wasm")).unwrap(),
        "output should be stable across staging directories"
    );
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("install Node.js for the host checks");
        return;
    }
    let host = Command::new("node")
        .current_dir(root)
        .args([
            "-e",
            r#"
        const assert = require('node:assert/strict');
        const mod = new WebAssembly.Module(require('node:fs').readFileSync('lib.wasm'));
        assert.deepEqual(WebAssembly.Module.imports(mod), []);
        const a = new WebAssembly.Instance(mod).exports, b = new WebAssembly.Instance(mod).exports;
        assert.equal(a.twice, undefined);
        a.request();
        assert.equal(a.readRoute(),2);
        assert.equal(b.readRoute(),0);
        assert.equal(a.emptyFilter(),0n);
        assert.equal(a.omitted(),0n);
        assert.equal(a.present(),42n);
        assert.equal(b.omitted(),0n);
        assert.equal(a.guarded(0n),32n);
        assert.equal(a.guarded(1n),33n);
        assert.equal(a.guarded(2n),-1n);
        assert.equal(a.readScalar(1n),128578n);
        assert.equal(b.readScalar(-1n),1577n);
        assert.equal(b.roundTrip(a.readScalar(2n)),1577n);
        for (const n of [0n,769n,128578n,1114111n]) assert.equal(a.roundTrip(n),n);
        for (const i of [-4n,3n,4294967297n,-9223372036854775808n]) {
            const fresh = new WebAssembly.Instance(mod).exports;
            assert.throws(()=>fresh.readScalar(i),WebAssembly.RuntimeError);
        }
        assert.equal(a.matchesName(65n,128578n),1);
        assert.equal(a.matchesName(66n,128578n),0);
        for (const n of [0n,55295n,57344n,1114111n]) assert.equal(a.scalarLen(n),1n);
        for (const n of [-1n,55296n,57343n,1114112n,4294967361n,9223372036854775807n]) {
            const fresh = new WebAssembly.Instance(mod).exports;
            assert.throws(()=>fresh.scalarLen(n),WebAssembly.RuntimeError);
        }
        assert.equal(a.add(9007199254740993n), 18014398509481993n);
        assert.equal(a.add(1n), 18014398509481995n);
        assert.equal(b.add(0n), 7n);
        assert.equal(a.clear(), undefined);
        assert.equal(a.add(0n), 0n);
        assert.equal(a.flip(0), 1);
        assert.equal(a.flip(1), 0);
        assert.equal(a.half(7), 3.5);
        for(const x of [0, -Math.PI/2, Math.PI/2, Math.PI, 12345.678]) {
            assert.ok(Math.abs(a.sine(x)-Math.sin(x)) < 1e-12);
            assert.ok(Math.abs(a.cosine(x)-Math.cos(x)) < 1e-12);
        }
        for (const y of [-1,-0,0,1]) for (const x of [-1,-0,0,1]) {
            const expected = Math.atan2(y,x);
            if (expected === 0) assert.equal(a.heading(y,x),expected);
            else assert.ok(Math.abs(a.heading(y,x)-expected)<1e-12);
        }
        for (const x of [-1,-0.5,0,0.5,1]) assert.ok(Math.abs(a.angle(x)-Math.acos(x))<1e-12);
        for (const x of [-700,-60,-1,-0.125,0,0.125,1,60,700]) {
            const expected = Math.exp(x);
            assert.ok(Math.abs(a.exponential(x)-expected) <= 2*Number.EPSILON*expected);
        }
        assert.equal(a.exponential(-1000),0);
        assert.equal(a.exponential(1000),Infinity);
        assert.equal(a.exponential(-Infinity),0);
        assert.ok(Number.isNaN(a.exponential(NaN)));
        assert.ok(Number.isNaN(a.angle(1.01)));
        assert.equal(a.down(-1.1),-2);
        assert.equal(a.magnitude(-0),0);
        assert.equal(a.larger(-0,0),0);
        assert.equal(a.larger(0,-0),0);
        assert.ok(Number.isNaN(a.larger(NaN,1)));
        assert.ok(Number.isNaN(a.larger(1,NaN)));
        assert.equal(a.positive(-9007199254740993n),9007199254740993n);
        assert.throws(()=>new WebAssembly.Instance(mod).exports.positive(-(1n<<63n)),WebAssembly.RuntimeError);
        assert.equal(a.exact(9007199254740994n),9007199254740993n);
        assert.equal(a.limit(Infinity,0,1),1);
        assert.equal(a.limit(-Infinity,0,1),0);
        assert.equal(a.limit(0.4,0,1),0.4);
        assert.ok(Number.isNaN(a.limit(NaN,0,1)));
        assert.throws(()=>a.limit(0,1,0),WebAssembly.RuntimeError);
        assert.throws(()=>b.limit(0,NaN,1),WebAssembly.RuntimeError);
    "#,
        ])
        .output()
        .unwrap();
    assert!(host.status.success(), "{host:?}");
}

#[test]
fn sdk_reports_invalid_exports_and_cli_requires_explicit_target_and_path() {
    let dir = tempdir().unwrap();
    let out = dir.path().join("lib.wasm");
    let source = "fn value(): int { return 1; }";
    let error = kyna_sdk::build_wasm(source, &out, &["missing"]).unwrap_err();
    assert!(error.contains("no entry function 'missing'"));
    fs::write(dir.path().join("main.ky"), source).unwrap();
    for args in [
        &["--export", "value"][..],
        &["--target", TARGET, "--export", "value"],
        &["--target", "unknown", "-o", "lib.wasm"],
        &["--target", TARGET, "--bundle", "pkg", "-o", "lib.wasm"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_ky"))
            .current_dir(dir.path())
            .args(["build", "main.ky"])
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{result:?}");
        assert!(!out.exists());
    }
}

#[test]
fn snapshots_are_checked_independent_copies_after_growth_and_reset() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("main.ky"),
        r#"
var samples: array<float> = [];
fn reset(x:float):void { samples = [x, 2.5]; }
fn corrupt():void { var raw:array = samples; raw[1] = "bad"; }
fn snapshot():array<float> { return samples; }
fn other(x:float):array<float> { var a:array<float> = [x]; return a; }
"#,
    )
    .unwrap();
    let out = build(dir.path(), &["reset", "corrupt", "snapshot", "other"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    fs::write(
        dir.path().join("snapshot.mjs"),
        include_str!("../../../tools/benchmark/waves/snapshot.mjs"),
    )
    .unwrap();
    let out = Command::new("node")
        .current_dir(dir.path())
        .args([
            "--input-type=module",
            "-e",
            r#"
import {copyFloats} from './snapshot.mjs';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const module = new WebAssembly.Module(readFileSync('lib.wasm'));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const create = () => new WebAssembly.Instance(module).exports;
const a = create(), b = create(), dest = new Float64Array(2);
assert.equal(a.snapshot(0n), 0n);
for (let i=0; i<4; i++) {
  a.reset(i);
  assert.equal(a.snapshot(-1n), -1n);
  assert.throws(()=>copyFloats(a.memory, a.snapshot, dest.subarray(1)), RangeError);
  assert.equal(copyFloats(a.memory,a.snapshot,dest),2);
  assert.deepEqual([...dest],[i,2.5]);
  const ptr = Number(a.snapshot(2n) & 0xffffffffn);
  new Float64Array(a.memory.buffer,ptr,2)[0]=99;
  a.memory.grow(1);
  assert.equal(copyFloats(a.memory,a.snapshot,dest),2);
  assert.equal(dest[0],i);
  assert.equal(copyFloats(a.memory,a.other,dest,4.25),1);
  assert.deepEqual([...dest],[4.25,2.5]);
  assert.equal(b.snapshot(0n),0n);
}
a.corrupt();
assert.throws(()=>a.snapshot(2n),WebAssembly.RuntimeError);
"#,
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}
