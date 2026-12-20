use std::{env, fs, process::Command};

#[test]
fn dot_accumulates_in_order_and_replays_invalid_ranges() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("dot.ky");
    let exe = dir.path().join(format!("dot{}", env::consts::EXE_SUFFIX));
    fs::write(
        &src,
        r#"fn dot(row: int, n: int): void {
    var a: array<float> = [1.0, 2.0, 10000000000000000.0, -10000000000000000.0, 3.0];
    var b: array<float> = [1.0, 1.0, 1.0];
    var value = 1.0;
    try {
        loop (var i = 0; i < n; i = i + 1) {
            value = value + a[row * 2 + i] * b[i];
        }
    } finally { print(value); }
}
dot(argInt(0), argInt(1));"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    for (row, count, expected, code) in [
        (0, 2, "4", None),
        (1, 3, "3", None),
        (i64::MAX, 0, "1", None),
        (-1, -2, "1", None),
        (2, 2, "4", Some("KRT2104")),
        (-1, 1, "1", Some("KRT2104")),
        (i64::MAX, 1, "1", Some("KRT2204")),
        (1, i64::MAX, "3", Some("KRT2104")),
    ] {
        for mode in ["text", "json"] {
            let run = Command::new(&exe)
                .env("KYNA_DIAGNOSTIC_FORMAT", mode)
                .args([row.to_string(), count.to_string()])
                .output()
                .unwrap();
            assert_eq!(run.status.success(), code.is_none(), "{run:?}");
            assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), expected);
            if let (Some(code), "json") = (code, mode) {
                let report: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
                let diagnostic = &report["diagnostics"][0];
                assert_eq!(diagnostic["code"], code);
                assert_eq!(diagnostic["range"]["start"]["line"], 7);
                assert_eq!(diagnostic["callFrames"][0]["function"], "dot");
            }
        }
    }
}

#[test]
fn row_guard_replays_partial_writes_and_reports_the_original_index() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("rows.ky");
    let exe = dir.path().join(format!("rows{}", env::consts::EXE_SUFFIX));
    let source = r#"fn layer(n:int, base:int):void {
    var w:array<float> = [1.0,2.0,-3.0,4.0,5.0,6.0];
    var b:array<float> = [0.0,1.0,2.0];
    var x:array<float> = [3.0,1.0];
    var y:array<float> = [-1.0,-1.0,-1.0];
    var d:array<float> = [42.0,42.0];
    try {
        for(var j=0;j<n;j=j+1){
            var z=b[j];
            for(var i=0;i<2;i=i+1){z=z+w[j*2+i]*x[base+i];}
            if(z<0.0){z=0.0;}
            y[j]=z;
            d[j]=0.0;
        }
    } finally {print(y[0],y[1],y[2],d[0],d[1]);}
}
layer(argInt(0),argInt(1));"#;
    fs::write(&src, source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    for (n, base, expected, line) in [
        (0, -1, "-1 -1 -1 42 42", 0),
        (2, 0, "5 0 -1 0 0", 0),
        (3, 0, "5 0 23 0 0", 13),
        (2, -1, "-1 -1 -1 42 42", 10),
        (2, i64::MAX, "-1 -1 -1 42 42", 10),
    ] {
        for mode in ["text", "json"] {
            let run = Command::new(&exe)
                .args([n.to_string(), base.to_string()])
                .env("KYNA_DIAGNOSTIC_FORMAT", mode)
                .output()
                .unwrap();
            assert_eq!(run.status.success(), line == 0, "{run:?}");
            assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), expected);
            if line != 0 && mode == "json" {
                let report: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
                let error = &report["diagnostics"][0];
                assert_eq!(error["code"], "KRT2104");
                assert_eq!(error["range"]["start"]["line"], line);
            }
        }
    }
}
