use std::{fs, process::Command};

#[test]
fn portable_exports_retain_types_state_and_exceptions() {
    if !Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|r| r.status.success())
        || !Command::new("rustup")
            .args(["component", "list", "--installed"])
            .output()
            .is_ok_and(|r| {
                let list = String::from_utf8_lossy(&r.stdout);
                (list.contains("rust-src") || std::env::var_os("KYNA_WASM_SYSROOT").is_some())
                    && list.contains("rust-std-wasm32-unknown-unknown")
            })
    {
        assert!(
            std::env::var_os("KYNA_REQUIRE_WASM").is_none(),
            "required Wasm test dependencies are missing"
        );
        eprintln!("requires node, rust-src and wasm32-unknown-unknown");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("sample.ky");
    let output = dir.path().join("sample.wasm");
    fs::write(
        &input,
        r#"
        var count=0;
        fn identity<T>(x:T):T{return x;}
        async fn read(n:int):int{return identity(n);}
        fn evaluate(n:int):int{
            count=count+1;
            const result=schedule(read(n));
            const t:u64=18446744073709551615;
            try {const over=t+u64(1);}catch(e){if(e.code=="KRT2204"){return await result+count;}}
            return -2;
        }
        fn high(x:u64):u64{return x;}
        fn round(x:f32):f32{return x+f32(1);}
        fn copy(b:bytes):bytes{return utf8Encode(utf8Decode(b));}
    "#,
    )
    .unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(&input)
        .args([
            "--target",
            "wasm32-unknown-unknown",
            "--export",
            "evaluate",
            "--export",
            "high",
            "--export",
            "round",
            "--export",
            "copy",
            "-o",
        ])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let node = Command::new("node")
        .args([
            "-e",
            r#"
        const assert=require('node:assert/strict');
        const moduleWasm=new WebAssembly.Module(require('fs').readFileSync(process.argv[1]));
        assert.deepEqual(WebAssembly.Module.imports(moduleWasm),[]);
        const e=new WebAssembly.Instance(moduleWasm).exports;
        assert.equal(e.evaluate(41n),42n);
        assert.equal(e.evaluate(41n),43n);
        assert.equal(BigInt.asUintN(64,e.high(-1n)),18446744073709551615n);
        assert.equal(e.round(16777216),16777216);
        const bytes=Buffer.from("سماء 🌟");
        const addr=e.kyna_bytes_reserve(bytes.length);
        new Uint8Array(e.memory.buffer,addr,bytes.length).set(bytes);
        const size=e.copy(0,bytes.length);
        assert.deepEqual(Buffer.from(e.memory.buffer,e.kyna_bytes_ptr(),size),bytes);
    "#,
        ])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        node.status.success(),
        "{}",
        String::from_utf8_lossy(&node.stderr)
    );

    fs::write(&input, "fn tick():int { await delay(25); return 42; }").unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(&input)
        .args([
            "--target",
            "wasm32-unknown-unknown",
            "--export",
            "tick",
            "-o",
        ])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let node = Command::new("node").args(["-e",r#"
        const assert=require('node:assert/strict');
        const m=new WebAssembly.Module(require('fs').readFileSync(process.argv[1]));
        let clock=0n;
        const e=new WebAssembly.Instance(m,{kyna:{now_ms:()=>clock,wait_ms:ms=>{clock+=ms}}}).exports;
        assert.equal(e.tick(),42n);
        assert.equal(clock,25n);
    "#]).arg(&output).output().unwrap();
    assert!(
        node.status.success(),
        "{}",
        String::from_utf8_lossy(&node.stderr)
    );

    fs::write(
        &input,
        r#"
        var hits=0;
        fn hit():void {hits=hits+1;}
        fn total():int {return hits;}
        fn distance():float {return geometryDistance([0,0],[3,4]);}
        fn title(s:str):str {return guiRead(guiWindow(s,10,20));}
        fn get():str {return httpGet("sample");}
        fn register():int {return guiAfter(1,hit);}
        fn missing():bool {try {guiQuit();}catch(e){return e.code=="KHOST2010";}return false;}
    "#,
    )
    .unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ky"));
    cmd.arg("build")
        .arg(&input)
        .args(["--target", "wasm32-unknown-unknown"]);
    for name in ["distance", "title", "get", "register", "total", "missing"] {
        cmd.args(["--export", name]);
    }
    let built = cmd.arg("-o").arg(&output).output().unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let node = Command::new("node")
        .args([
            "--input-type=module",
            "-e",
            r#"
        import assert from "node:assert/strict";
        import fs from "node:fs";
        import {pathToFileURL} from "node:url";
        const {instantiateKyna}=await import(pathToFileURL(process.argv[2]));
        let hit;
        const api=instantiateKyna(new WebAssembly.Module(fs.readFileSync(process.argv[1])),{
            geometry_distance:(a,b)=>Math.hypot(...a.map((x,i)=>Number(x-b[i]))),
            gui_window:(s,w,h)=>{assert.deepEqual([s,w,h],["🌟",10n,20n]);return 8n},
            gui_read:id=>"title "+id,
            service_http_get:key=>key+"!",
            gui_after:(ms,f)=>{ hit=f; return ms; }
        });
        const text=n=>Buffer.from(api.memory.buffer,api.kyna_bytes_ptr(),n).toString();
        const ptr=api.kyna_bytes_reserve(4);
        new Uint8Array(api.memory.buffer,ptr,4).set(Buffer.from("🌟"));
        assert.equal(text(api.title(0,4)),"title 8");
        assert.equal(text(api.get()),"sample!");
        assert.equal(api.distance(),5);
        assert.equal(api.register(),1n);
        hit();hit.release();
        assert.equal(api.total(),1n);
        assert.equal(api.missing(),1);
    "#,
        ])
        .arg(&output)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/wasm/host.mjs"
        ))
        .output()
        .unwrap();
    assert!(
        node.status.success(),
        "{}",
        String::from_utf8_lossy(&node.stderr)
    );
}
