use kyna_compiler::{check_detailed, Session};

fn reject(source: &str) {
    let diagnostic = check_detailed(source).expect_err(source);
    assert!(
        diagnostic.start < diagnostic.end && diagnostic.end <= source.len(),
        "{diagnostic:?}"
    );
}

#[test]
fn record_keys_respect_named_and_index_contracts() {
    let counts = "intf Counts { [key: str]: int; } const c: Counts = {ok: 1};";
    for bad in [
        r#"c["ok"] = "oops";"#,
        r#"const s: str = c["ok"];"#,
        r#"const k="ok"; c[k]=false;"#,
    ] {
        reject(&format!("{counts} {bad}"));
    }
    reject(r#"intf Counts { [key: str]: int; } const c: Counts = {ok: "bad"};"#);
    reject(r#"intf Entry { ok: int; } const c: Entry = {ok: 1}; c["ok"]="bad";"#);
    Session::default()
        .submit(&format!(
            r#"{counts} c["ok"]=5; if(c["ok"] != 5) {{ throw 1; }}"#
        ))
        .unwrap();
}

#[test]
fn a_call_can_invalidate_a_captured_guard() {
    let prefix = "fn f(): int { var x: int? = 1; fn clear(): void { x = null; }";
    reject(&format!(
        "{prefix} if(x == null) {{ return 0; }} clear(); return x; }}"
    ));
    check_detailed(&format!(
        "{prefix} clear(); if(x == null) {{ return 0; }} return x; }}"
    ))
    .unwrap();
    check_detailed(&format!(
        "{prefix} var y: int? = 2; if(y == null) {{ return 0; }} clear(); return y; }}"
    ))
    .unwrap();
}

#[test]
fn predicates_check_input_output_and_nullable_results() {
    let prefix = "const a: array<int> = [1]; fn wrong(s:str):bool{return true;} fn bad(i:int):str{return \"x\";} fn no(i:int):bool{return false;}";
    for call in [
        "find(a,wrong)",
        "any(a,wrong)",
        "all(a,bad)",
        "a.some(bad)",
        "a.every(wrong)",
        "a.find(wrong)",
    ] {
        reject(&format!("{prefix} print({call});"));
    }
    reject(&format!("{prefix} const v:int = find(a,no);"));
    Session::default()
        .submit(&format!(
            "{prefix} const v:int? = a.find(no); if(v != null){{throw 1;}}"
        ))
        .unwrap();
}

#[test]
fn empty_removals_and_queue_reads_are_nullable() {
    for call in [
        "pop(xs)",
        "xs.pop()",
        "peekQueue(xs)",
        "dequeue(xs)",
        "xs.first()",
    ] {
        reject(&format!("const xs: array<int> = []; const n:int = {call};"));
        reject(&format!("const xs = [1]; const s:str = {call};"));
        for (input, expected) in [("[]", "null"), ("[7]", "7")] {
            Session::default().submit(&format!("const xs:array<int> = {input}; const n:int? = {call}; if(n != {expected}) {{throw 1;}}")).unwrap();
        }
    }
}

#[test]
fn unique_retains_element_type() {
    reject("const s:str = unique([1, 1])[0];");
    Session::default().submit("const xs:array<int> = []; const a:array<int> = unique(xs); const b:array<int> = unique([1,1,2]); if(len(a)!=0 || len(b)!=2 || b[1]!=2){throw 1;}").unwrap();
}

#[test]
fn retry_uninitialized_global_after_throw() {
    let mut session = Session::default();
    session.submit("const raw:any = \"oops\";").unwrap();
    assert!(session
        .submit("const v:int = raw;")
        .unwrap_err()
        .contains("KRT2200"));
    session.submit("const v:int = 42;").unwrap();
    session
        .submit("if(v != 42 || raw != \"oops\"){throw 1;}")
        .unwrap();
    assert!(session
        .submit("const v = 0;")
        .unwrap_err()
        .contains("duplicate binding"));
}

#[test]
fn inherited_index_contracts_and_optional_literal_keys() {
    let source = r#"intf Map<T> { [key: str]: T; }
        intf Counts extends Map<int> {}
        const counts: Counts = {ready: "wrong"};"#;
    let error = check_detailed(source).unwrap_err();
    assert_eq!(&source[error.start..error.end], "\"wrong\"");
    reject("intf A { [k:str]: int; } intf B { [k:str]: bool; } intf C extends A,B {}");
    reject(r#"intf Entry { ok: int; } const c:Entry={ok:1}; const v:str=c["ok"];"#);
    Session::default()
        .submit(
            r#"intf Row { count?:int; }
        const row:Row={}; const n:int?=row["count"]; if(n!=null){throw 1;}"#,
        )
        .unwrap();
}

#[test]
fn read_only_captures_preserve_guards_and_indirect_writes_invalidate_them() {
    check_detailed("fn f():int { var x:int?=1; fn read():int? { return x; } if(x==null){return 0;} read(); return x; }").unwrap();
    reject("fn f():int { var x:int?=1; fn clear():void { x=null; } const alias=clear; if(x==null){return 0;} alias(); return x; }");
}
