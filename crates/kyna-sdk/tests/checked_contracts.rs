use kyna_sdk::{build, check, check_detailed, Session};
use std::process::Command;

fn rejects(source: &str, code: &str, token: &str) -> String {
    let diagnostic = check_detailed(source).unwrap_err();
    assert_eq!(diagnostic.code, code, "{source}: {diagnostic}");
    assert_eq!(&source[diagnostic.start..diagnostic.end], token, "{source}");
    diagnostic.message
}

#[test]
fn instance_contracts_require_public_instance_fields() {
    for modifiers in ["private", "protected", "public static"] {
        let declaration =
            format!("intf Named {{ name: str; }} class User {{ {modifiers} name: str; }}");
        rejects(
            &format!("{declaration} const user: Named = new User();"),
            "KSEM1506",
            "user",
        );
        rejects(
            &declaration.replace("class User", "class User implements Named"),
            "KSEM1506",
            "Named",
        );
    }
    check("intf Named { name: str; } class User { public name: str; } class Admin extends User implements Named {}").unwrap();
}

#[test]
fn bound_methods_keep_their_call_signatures() {
    let prefix =
        "class A { public func plus(x: int): int { return x + 1; } } const f = new A().plus;";
    rejects(&format!("{prefix} f(false);"), "KSEM1202", "false");
    rejects(&format!("{prefix} f();"), "KSEM1201", ")");
    rejects(
        &format!("{prefix} const bad: str = f(1);"),
        "KSEM1505",
        "bad",
    );
    check(&format!("{prefix} const ok: int = f(1);")).unwrap();
}

#[test]
fn declarations_cannot_erase_an_existing_type_contract() {
    for source in [
        "class User {} type User = int;",
        "type User = int; intf User {}",
    ] {
        rejects(source, "KSEM1102", "User");
    }
    rejects("intf A extends Missing<int> {}", "KSEM1506", "Missing");
    rejects("intf A { n: int; n: str; }", "KSEM1102", "n");
    rejects("intf A { n(): int; n: str; }", "KSEM1102", "n");
    rejects(
        "intf A { n: int; } intf B extends A { n: str; }",
        "KSEM1102",
        "n",
    );
    rejects(
        "intf A<T> { n: T; } intf B extends A<int>, A<str> {}",
        "KSEM1506",
        "A",
    );
    check("intf Root { n: int; } intf L extends Root {} intf R extends Root {} intf Both extends L, R {} const ok: Both = {n: 1};").unwrap();
}

#[test]
fn nested_contract_errors_identify_the_member_and_both_types() {
    let message = rejects("intf Health { status: str; } intf Response { body: Health; } const response: Response = {body: {status: 42}};", "KSEM1506", "response");
    assert_eq!(
        message,
        "in field 'body', field 'status' expected str, found int"
    );
}

#[test]
fn arrow_contracts_are_checked_like_named_functions() {
    rejects(
        "const invalid = (x: int): int => { return false; };",
        "KSEM1507",
        "return",
    );
    rejects("const f = (x: int, x: str) => {};", "KSEM1104", "x");
    rejects(
        "const f = (x: int): int => { if (x > 0) { return x; } };",
        "K0000",
        "(",
    );
    rejects(
        "const f = (x: int): int => { return x; }; f(false);",
        "KSEM1202",
        "false",
    );
}

#[test]
fn arrow_captures_and_bound_calls_work_natively_and_interactively() {
    let source = r#"
        func offset(n: int): fn(int): int {
            return (x: int): int => { return n + x; };
        }
        class Scale { public fn double(n: int): int { return n * 2; } }
        const twice: func(int): int = new Scale().double;
        const compute = offset(1);
        const answer: int = twice(compute(20));
        const read: func = (): int => { return answer; };
        if (read() != 42) { throw "wrong result"; }
    "#;
    let mut session = Session::default();
    session.submit(source).unwrap();
    assert!(session.submit("twice(false);").is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join(format!("arrows{}", std::env::consts::EXE_SUFFIX));
    build(source, &path).unwrap();
    let output = Command::new(path).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn nested_arrow_returns_do_not_change_the_outer_result() {
    check(
        "fn outer() { const f: func = (n: int): int => { return n + 1; }; print(f(1)); } outer();",
    )
    .unwrap();
}

#[test]
fn arrow_parameters_shadow_imports_inside_the_body_only() {
    use kyna_sdk::modules::{ModuleOptions, ModuleProgram};
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("util.ky"),
        "export fn add(x:int):int {return x + 1;}",
    )
    .unwrap();
    let entry = dir.path().join("main.ky");
    let source = r#"import { add } from "./util.ky";
        const local = (add: int): int => { return add + 1; };
        const answer: int = add(local(40));"#;
    std::fs::write(&entry, source).unwrap();
    ModuleProgram::check(&entry, source, &ModuleOptions::default()).unwrap();
}

#[test]
fn bad_arguments_point_at_the_offending_value() {
    for source in [
        "fn sum(a: int, b: int): int { return a+b; } sum(1, false);",
        "const sum = (a: int, b: int): int => { return a+b; }; sum(1, false);",
        "class A { public fn f(a: int, b: int) {} } new A().f(1, false);",
        "class A { public init(a: int, b: int) {} } new A(1, false);",
    ] {
        rejects(source, "KSEM1202", "false");
    }
}

#[test]
fn initialized_fields_keep_their_type_on_reads() {
    rejects(
        "class C { public n: int = 1; } const bad: str = new C().n;",
        "KSEM1505",
        "bad",
    );
    rejects(
        "class C { public static n: int = 1; } const bad: str = C.n;",
        "KSEM1505",
        "bad",
    );
    Session::default().submit("class C { public n: int = 1; public static m: int = 2; } const c = new C(); c.n = 3; C.m = 4; if (c.n + C.m != 7) { throw 0; }").unwrap();
}

#[test]
fn fields_without_initializers_check_nonnullable_destinations() {
    let prefix = "class Sample { public n: int; } const item = new Sample();";
    rejects(
        &format!("{prefix} const label: str = item.n;"),
        "KSEM1505",
        "label",
    );
    rejects(
        &format!("{prefix} fn log(s: str): void {{}} log(item.n);"),
        "KSEM1202",
        "item",
    );
    let source = format!("{prefix} const missing: int? = item.n; if (missing != null) {{ throw 0; }} item.n = 42; const answer: int = item.n; if (answer != 42) {{ throw 0; }}");
    Session::default().submit(&source).unwrap();
    assert!(kyna_sdk::run(&source, &[]).unwrap().success());
}

#[test]
fn indexed_interfaces_check_fields_reads_and_writes() {
    rejects("intf Wrong { [key: int]: str; }", "KSEM2403", "Wrong");
    rejects(
        "intf Conflict { [a: str]: int; [b: str]: str; }",
        "KSEM1506",
        "Conflict",
    );
    let prefix = "intf Map<T> { [key: str]: T; } intf Counts extends Map<int> {}";
    rejects(
        &format!("{prefix} const counts: Counts = {{x: false}};"),
        "KSEM1506",
        "counts",
    );
    let setup = format!("{prefix} const counts: Counts = {{x: 1}};");
    rejects(
        &format!(r#"{setup} const bad: str = counts["x"];"#),
        "KSEM1505",
        "bad",
    );
    assert!(check(&format!(r#"{setup} counts["x"] = false;"#)).is_err());
    let source = format!(r#"{setup} counts["x"] = 42; if (counts["x"] != 42) {{ throw 0; }}"#);
    Session::default().submit(&source).unwrap();
    assert!(kyna_sdk::run(&source, &[]).unwrap().success());
    rejects(
        "intf Callable { (x: int): str; } class Empty implements Callable {}",
        "KSEM1506",
        "Callable",
    );
    rejects(
        &format!("{prefix} class Secret implements Counts {{ private x: int = 1; }}"),
        "KSEM1506",
        "Counts",
    );
}

#[test]
fn writable_fields_cannot_widen_through_aliases() {
    let prefix = "intf Box { n: num; } const a = {n: 1};";
    for tail in [
        "const b: Box = a;",
        "intf Outer { inner: Box; } const b: Outer = {inner:a};",
        "intf Index { [key: str]: num; } const b: Index = a;",
        "class C { public n:int = 1; } const b: Box = new C();",
    ] {
        rejects(&format!("{prefix} {tail}"), "KSEM1506", "b");
    }
    check(&format!(
        "{prefix} const b:Box={{n:1}}; b.n=1.5; const c:Box=b;"
    ))
    .unwrap();
    check(&format!(
        "{prefix} intf Outer {{ inner: Box; }} const b:Outer={{inner:{{n:1}}}};"
    ))
    .unwrap();
}

#[test]
fn scalar_null_union_is_nullable_in_both_directions() {
    let source = "fn f(x: null | int): int? {return x;} const x:int?=null; const y:int | null=f(x); const z:num?=y; const n:int?=f(3);";
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    rejects("const x:int | null=null; const y:int=x;", "KSEM1505", "y");
    rejects("fn f():void{} const x=f();", "KSEM1505", "x");
    assert_eq!(
        rejects(
            "const a:array<int> = [1]; const b:array<num> = a;",
            "KSEM1505",
            "b"
        ),
        "expected array<num>, found array<int>"
    );
}

fn run_native(source: &str) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join(format!("contract{}", std::env::consts::EXE_SUFFIX));
    build(source, &path).unwrap();
    let output = Command::new(path).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn dynamic_union_contracts_match_in_native_and_interactive_execution() {
    let source = r#"
        type Choice = int | bool;
        fn accept(x:Choice): Choice { return x; }
        fn convert(x:any): Choice { return x; }
        const i:any=1;
        const t:any=true;
        const a:Choice=accept(i);
        const b:Choice=convert(t);
        const c:bool | num?=i;
        const bad:any="wrong";
        var failures=0;
        try { const invalid:Choice=bad; } catch(e) { if(e.code=="KRT2200"){ failures=failures+1; } }
        try { accept(bad); } catch(e) { if(e.code=="KRT2200"){ failures=failures+1; } }
        try { convert(bad); } catch(e) { if(e.code=="KRT2200"){ failures=failures+1; } }
        const values:array<Choice> = [];
        push(values, true);
        const alias:any=values;
        alias[0]=bad;
        try {const invalid:Choice=values[0];} catch(e){if(e.code=="KRT2200"){failures=failures+1;}}
        values[0]=1;
        if(failures!=4){throw "unchecked union";}
    "#;
    Session::default().submit(source).unwrap();
    run_native(source);
}

#[test]
fn generic_calls_preserve_the_argument_type() {
    let source = r#"
        fn identity<T>(x:T):T { return x; }
        fn first<T>(xs:array<T>):T {return xs[0];}
        fn choose<T:num>(x:T,y:T):T { if(x>y){return x;} return y; }
        fn second<T,U>(x:T,y:U):U {return y;}
        const n:int=identity(42);
        const s:str=first(["abc"]);
        const h:float=choose(2.0,1.0);
        const t:bool=second(1,true);
        if(n!=42 || s!="abc" || h!=2.0 || !t){throw "wrong generic result";}
    "#;
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    rejects(
        &format!("{source} const bad:str=identity(1);"),
        "KSEM1505",
        "bad",
    );
    rejects(&format!("{source} choose(1,2.0);"), "KSEM1202", "2.0");
    rejects(&format!("{source} choose(true,false);"), "KSEM1202", "true");
    rejects("fn bogus<T>(x:T):T {return 42;}", "KSEM1507", "return");
    run_native(source);
}

#[test]
fn generic_classes_keep_distinct_member_contracts() {
    let source = r#"
        class Box<T> {
            public value:T;
            public init(x:T) {self.value=x;}
            public fn get():T {return self.value;}
            public fn put(x:T):void {self.value=x;}
        }
        fn read(box:Box<int>):int {return box.get();}
        const a:Box<int> = new Box<int>(1);
        const b=new Box<str>("ok");
        a.put(2);
        if(read(a)!=2 || b.get()!="ok"){throw "bad box";}
    "#;
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    rejects(&format!("{source} a.put(false);"), "KSEM1202", "false");
    rejects(&format!("{source} const x:Box<int> = b;"), "KSEM1505", "x");
    rejects(
        &format!("{source} const x = new Box<int>(false);"),
        "KSEM1202",
        "false",
    );
    run_native(source);
}

#[test]
fn futures_are_lazy_and_cache_results_and_failures() {
    let source = r#"
        var calls=0;
        async fn inc(x:int):int {calls=calls+1;return x+1;}
        async fn twice(x:int):int {return await inc(await inc(x));}
        async fn broken():void {calls=calls+1; throw "oops";}
        var x=40;
        const pending:Future<int> = twice(x);
        x=0;
        if(calls!=0){throw "eager";}
        if(await pending!=42 || await pending!=42 || calls!=2){throw "bad result";}
        const bad=broken();
        var caught=0;
        try {await bad;} catch(e){caught=caught+1;}
        try {await bad;} catch(e){caught=caught+1;}
        if(caught!=2 || calls!=3){throw "bad error";}
        if(await 1!=1){throw "legacy await";}
    "#;
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    rejects(
        "async fn answer():int{return 42;} const n:int=answer();",
        "KSEM1505",
        "n",
    );
    run_native(source);
}

#[test]
fn integer_widths_check_literals_conversions_and_operators() {
    let source = r#"
        const max:byte=255;
        const step:u8=1;
        const low:i8=-128;
        const small:u16=max;
        const wide:i32=small;
        const huge:u32=4294967295;
        const signed:i16=low;
        const copy:i64=wide;
        const items:array<u8> = [0,255];
        var caught=0;
        try {const over=max+step;} catch(e){if(e.code=="KRT2204"){caught=caught+1;}}
        try {const bad=u8(-1);} catch(e){if(e.code=="KRT2204"){caught=caught+1;}}
        try {const invalid=-low;} catch(e){if(e.code=="KRT2204"){caught=caught+1;}}
        if(caught!=3 || copy!=255 || items[1]!=max){throw "bad width";}
    "#;
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    rejects("const x:u8=256;", "KSEM1604", "x");
    rejects("const x:u8=-1;", "KSEM1604", "x");
    rejects("const x:i8=-129;", "KSEM1604", "x");
    rejects("const x:array<u8> = [256];", "KSEM1604", "x");
    rejects("const a:int=1;const x:u8=a;", "KSEM1505", "x");
    run_native(source);
}

#[test]
fn enum_matches_bind_typed_payloads_and_require_coverage() {
    let source = r#"
        enum Result { Ok(int), Failed(str), Empty }
        fn read(r:Result):int {
            return match(r){Result.Ok(n)=>n;Result.Failed(message)=>len(message);Result.Empty()=>0;};
        }
        if(read(Result.Ok(42))!=42 || read(Result.Empty())!=0 || read(Result.Failed("bad"))!=3){throw "wrong arm";}
    "#;
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    rejects(&format!("{source} Result.Ok(false);"), "KSEM1202", "false");
    rejects(
        &format!("{source} const bad=match(Result.Empty()){{Result.Empty()=>1;}};"),
        "KSEM1401",
        "(",
    );
    run_native(source);
}

#[test]
fn fixed_width_and_bytes_boundaries() {
    let source = r#"
        const top:u64=18446744073709551615;
        const one:u64=1;
        const prev=top-one;
        if(prev+one!=top || prev>=top){throw "precision";}
        const x:f32=16777216.0;
        const y:f32=1.0;
        if(x+y!=x){throw "binary32";}
        const text="مرحبا 🐈";
        const b:bytes=utf8Encode(text);
        const copy=bytesToArray(b);
        copy[0]=0;
        if(utf8Decode(b)!=text || b[0]==copy[0]){throw "alias";}
        var caught=0;
        try {const overflow=top+one;} catch(e){if(e.code=="KRT2204"){caught=caught+1;}}
        try {const bad=utf8Decode(bytesFromArray([255]));} catch(e){if(e.code=="KTEXT2001"){caught=caught+1;}}
        if(caught!=2){throw "missing errors";}
    "#;
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    run_native(source);
    assert!(check("const data=utf8Encode(\"hi\");data[0]=1;").is_err());
}

#[test]
fn nested_generic_contracts_are_substituted() {
    let source = r#"
        type Grid<T> = array<array<T>>;
        intf Entry<T> {value:T;}
        fn extract<T>(entry:Entry<T>):T {return entry.value;}
        fn applyOne<T,U>(x:T, f:fn(T):U):U {return f(x);}
        fn firstCell<T>(g:Grid<T>):T {return g[0][0];}
        fn present<T>(x:T):T? {return x;}
        fn positive(x:int):bool {return x>0;}
        const g:Grid<int> = [[42]];
        const e:Entry<int> = {value:firstCell(g)};
        const n:int=extract(e);
        const ok:bool=applyOne(n,positive);
        const result:int?=present(n);
        if(!ok || result!=42){throw "bad generics";}
    "#;
    check(source).unwrap();
    Session::default().submit(source).unwrap();
    run_native(source);
    assert!(check(&format!("{source} const bad:str=extract(e);")).is_err());
}

#[test]
fn scheduled_tasks_are_fifo_and_cancellation_is_observable() {
    let source = r#"
        var order=0;
        async fn mark(n:int):int {order=order*10+n;return n;}
        async fn failLater():void {throw "bad";}
        const first=schedule(mark(1));
        const second=schedule(mark(2));
        const third=schedule(mark(3));
        const again=schedule(first);
        if(!cancel(second) || cancel(second)){throw "cancel";}
        if(!runNext() || order!=1 || cancel(first)){throw "dispatch";}
        const broken=schedule(failLater());
        runTasks();
        if(order!=13 || await third!=3 || runNext()){throw "queue";}
        var caught=0;
        try {await second;} catch(e){if(e.code=="KRT2303"){caught=caught+1;}}
        try {await broken;} catch(e){caught=caught+1;}
        if(caught!=2){throw "error lost";}
    "#;
    Session::default().submit(source).unwrap();
    run_native(source);
}

#[test]
fn timers_allow_ready_work_and_can_be_cancelled() {
    let source = r#"
        var done=false;
        async fn mark():void {done=true;}
        const timer=schedule(delay(60000));
        const work=schedule(mark());
        if(!runNext() || !done || !cancel(timer)){throw "timer blocked ready work";}
        await delay(1);
        if(runNext()){throw "timer was left queued";}
        try {await timer;} catch(e){if(e.code=="KRT2303"){done=false;}}
        if(done){throw "timer cancellation was lost";}
    "#;
    Session::default().submit(source).unwrap();
    run_native(source);
}

#[test]
fn running_tasks_can_be_cancelled_at_loop_checkpoints() {
    let source = r#"
        var progress=0;
        async fn work():void {while(progress<10000){progress=progress+1;}}
        const running=schedule(work());
        async fn stop():void {if(cancel(running)){progress=42;}}
        const stopper=schedule(stop());
        var caught=false;
        try {await running;}catch(e){caught=e.code=="KRT2303";}
        if(!caught || progress!=42 || cancel(running)){throw "running cancellation";}
        await stopper;
    "#;
    Session::default().submit(source).unwrap();
    run_native(source);
}

#[test]
fn async_file_io_is_lazy_and_delivers_errors_on_await() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.txt");
    let source = r#"
        const path=PATH;
        const pending=writeFileAsync(path,"hello");
        if(fileExists(path)){throw "eager";}
        if(!await pending){throw "write";}
        const reading=schedule(readFileAsync(path));
        yieldTask();
        if(await reading!="hello"){throw "read";}
        removePath(path);
        var caught=false;
        try {await readFileAsync(path);}catch(e){caught=e.code=="KFS2001";}
        if(!caught){throw "missing";}
    "#
    .replace("PATH", &format!("{:?}", path));
    Session::default().submit(&source).unwrap();
    run_native(&source);
}
