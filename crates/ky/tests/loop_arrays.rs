use std::{fs, process::Command};

const SOURCE: &str = r#"
var h:array<float>=[1.0,2.0];
var alias:array<float>=h;
fn update():float {
    for(var i=0;i<2;i=i+1){
        alias[i]=h[i]+1.0;
        h[i]=h[i]+alias[i];
    }
    return h[0]+h[1];
}
fn replace():void {h=[7.0,8.0];}
fn indirect():float {
    var sum=0.0;
    for(var i=0;i<2;i=i+1){sum=sum+h[0];replace();}
    return sum;
}
fn direct():float {
    var sum=0.0;
    for(var i=0;i<2;i=i+1){sum=sum+h[0];h=[3.0,4.0];}
    return sum;
}
fn read(n:int):float {
    var sum=0.0;
    for(var i=0;i<n;i=i+1){sum=sum+h[i];}
    return sum;
}
fn corrupt():void {var raw:array=h;raw[0]="bad";}
"#;

#[test]
fn checked_global_arrays_keep_aliases_and_failure_order() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("loop.ky");
    fs::write(
        &input,
        format!(
            r#"{SOURCE}
print(update(),indirect(),direct(),read(2));
try {{read(3);}} catch(e) {{ print(e.code); }}
corrupt();
print(read(0));
try {{read(1);}} catch(e) {{ print(e.code); }}
"#
        ),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(&input)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        "10 11 10 7\nKRT2104\n0\nKRT2200"
    );
}

#[test]
fn standalone_loops_reload_replaced_arrays_and_trap_on_bad_elements() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("loop.ky");
    fs::write(&input, SOURCE).unwrap();
    let mut build = Command::new(env!("CARGO_BIN_EXE_ky"));
    build.current_dir(tmp.path()).args([
        "build",
        "loop.ky",
        "--target",
        "wasm32-unknown-unknown",
        "-o",
        "loop.wasm",
    ]);
    for name in ["update", "direct", "indirect", "read", "corrupt"] {
        build.args(["--export", name]);
    }
    let result = build.output().unwrap();
    assert!(result.status.success(), "{result:?}");
    let result = Command::new("node")
        .current_dir(tmp.path())
        .args([
            "-e",
            r#"
const assert=require('node:assert/strict');
const mod=new WebAssembly.Module(require('fs').readFileSync('loop.wasm'));
const a=new WebAssembly.Instance(mod).exports,b=new WebAssembly.Instance(mod).exports;
assert.equal(a.update(),10);
assert.equal(a.indirect(),11);
assert.equal(a.direct(),10);
assert.equal(a.read(2n),7);
assert.throws(()=>a.read(3n),WebAssembly.RuntimeError);
assert.equal(b.read(2n),3);
b.corrupt();
assert.equal(b.read(0n),0);
assert.throws(()=>b.read(1n),WebAssembly.RuntimeError);
"#,
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
}
