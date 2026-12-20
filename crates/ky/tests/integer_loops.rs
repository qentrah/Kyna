use std::{env, fs, process::Command};

#[test]
fn guarded_loops_and_traced_fallback_agree_on_faults_and_partial_progress() {
    let program = r#"
fn run(n: int, huge: int): void {
    var a: array<int> = [2, 3, 5, 7, 11, 13, 17, 19, 23, 23, 23];
    var sum = 1;
    for (var i=0; i<len(a); i=i+1) {
        const v=a[i];
        if(v<10) {sum=sum+v*5;} else {sum=sum-v;}
    }
    print(sum);
    var key=23;
    for (var i=0; i<len(a); i=i+1) {
        if (a[i]==key) {print(i); key=0;}
    }
    var lo=1;
    var hi=len(a);
    while (lo<hi) {
        const mid=intDiv(lo+hi,2);
        if (a[mid]<23) {lo=mid+1;} else {hi=mid;}
    }
    print(lo,hi);
    var prefix=10;
    try {
        for(var i=0; i<n; i=i+1) {prefix=prefix+a[i]; a[i]=prefix;}
    } catch(err) {print(err.code);}
    print(prefix,a[0],a[10]);
    var b: array<int> = [5, huge, 0-5];
    var sum2=1;
    try {
        for(var i=0; i<len(b); i=i+1) {
            const v=b[i];
            if(v>0) {sum2=sum2+v*2;} else {sum2=sum2-v;}
        }
    } catch(err) {print(err.code, sum2);}
    var c: array<int> = [5, 1, 0-1];
    var acc=huge-5;
    try {
        for(var i=0;i<len(c);i=i+1) {acc=acc+c[i]; c[i]=acc;}
    } catch(err) {print(err.code,acc,c[0],c[1],c[2]);}
    var total=huge-5;
    try {
        for(var i=0;i<len(c);i=i+1) {total=total+b[i];}
    } catch(err) {print(err.code,total);}
    var low=huge-1;
    var high=huge;
    try {
        while(low<high) {
            const m=intDiv(low+high,2);
            if(a[m]<key) {low=m+1;} else {high=m;}
        }
    } catch(err) {print(err.code,low,high);}
}
run(12,9223372036854775807);
"#;
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("loops.ky");
    let exe = dir.path().join(format!("app{}", env::consts::EXE_SUFFIX));
    fs::write(&src, program).unwrap();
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
    for format in ["text", "json"] {
        let output = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", format)
            .output()
            .unwrap();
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
                "-43",
                "8",
                "8 8",
                "KRT2104",
                "156 12 156",
                "KRT2204 11",
                "KRT2204 9223372036854775807 9223372036854775807 1 -1",
                "KRT2204 9223372036854775807",
                "KRT2204 9223372036854775806 9223372036854775807"
            ]
        );
    }
}
