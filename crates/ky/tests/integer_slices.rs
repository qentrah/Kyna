use std::{env, fs, process::Command};

#[test]
fn optimized_loops_preserve_partial_writes_ties_and_failures() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("slices.ky");
    let exe = dir
        .path()
        .join(format!("slices{}", env::consts::EXE_SUFFIX));
    let program = r#"
fn run(n:int):void {
    var a: array<int> = [5,2,2,3];
    var best=0;
    try {
        for(var i=1; i<n; i=i+1) {if (a[i]<a[best]) {best=i;}}
    } catch(e) {print(e.code,best);}
    var changed=false;
    try {
        for(var i=1; i<n; i=i+1) {
            const x=a[i-1];
            const y=a[i];
            if(x>y) {a[i-1]=y; a[i]=x; changed=true;}
        }
    } catch(e) {print(e.code,changed,a[0],a[1],a[2],a[3]);}
    var j=4;
    try {
        while(j>0 && a[j-1]>1) {a[j]=a[j-1]; j=j-1;}
    } catch(e) {print(e.code,j);}
    var keys: array<int> = [0,1,0,3];
    var bins: array<int> = [0,0];
    try {
        for(var i=0;i<len(keys);i=i+1) {const x=keys[i];bins[x]=bins[x]+1;}
    } catch(e) {print(e.code,bins[0],bins[1]);}
    var pos=3;
    const k=0;
    try {
        for(var i=0;i<bins[k];i=i+1) {a[pos]=k;pos=pos+1;}
    } catch(e) {print(e.code,pos,a[3]);}
    var repeated: array<int> = [1,1,1,1];
    bins[1]=9223372036854775805;
    try {
        for(var i=0;i<len(repeated);i=i+1) {const x=repeated[i];bins[x]=bins[x]+1;}
    } catch(e) {print(e.code,bins[1]);}
    var mixed: array<int> = [0,1,0,1,1,1,1,1];
    bins[1]=9223372036854775803;
    try {
        for(var i=0;i<len(mixed);i=i+1) {const x=mixed[i];bins[x]=bins[x]+1;}
    } catch(e) {print(e.code,bins[0],bins[1]);}
    bins[1]=9223372036854775807;
    for(var i=0;i<len(keys);i=i+1) {const x=keys[i];bins[x]=bins[x]+1;}
}
run(5);
"#;
    fs::write(&src, program).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for mode in ["text", "json"] {
        let output = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", mode)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .collect::<Vec<_>>(),
            [
                "KRT2104 1",
                "KRT2104 true 2 2 3 5",
                "KRT2104 4",
                "KRT2104 2 1",
                "KRT2104 4 0",
                "KRT2204 9223372036854775807",
                "KRT2204 4 9223372036854775807"
            ]
        );
        if mode == "json" {
            let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
            let d = &report["diagnostics"][0];
            assert_eq!(d["code"], "KRT2204");
            assert_eq!(d["range"]["bytes"]["start"], program.rfind('+').unwrap());
        } else {
            assert!(String::from_utf8_lossy(&output.stderr).contains("KRT2204"));
        }
    }
}

#[test]
fn insertion_pass_keeps_stride_prefix_and_partial_writes() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("insertion.ky");
    let exe = dir
        .path()
        .join(format!("insertion{}", env::consts::EXE_SUFFIX));
    fs::write(
        &src,
        r#"
fn run(gap:int,n:int):void {
    var a:array<int> = [5,4,3,2,1,-1];
    try {
        for(var i=gap;i<n;i=i+1){
            const v=a[i];
            var j=i;
            while(j>=gap && a[j-gap]>v){a[j]=a[j-gap];j=j-gap;}
            a[j]=v;
        }
    } catch(e) {print(e.code);}
    print(a[0],a[1],a[2],a[3],a[4],a[5]);
}
run(1,5);run(2,6);run(0,6);run(-1,6);run(1,7);
"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = Command::new(exe).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .collect::<Vec<_>>(),
        [
            "1 2 3 4 5 -1",
            "1 -1 3 2 5 4",
            "5 4 3 2 1 -1",
            "KRT2104",
            "5 4 3 2 1 -1",
            "KRT2104",
            "-1 1 2 3 4 5"
        ]
    );
}
