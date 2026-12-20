use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn inherited_members_cannot_be_overwritten() {
    for (source, origin, reason) in [
        (
            "intf Named<T> extends Base { name?: str; value: T; (a: int): str; [key: str]: int; }",
            "Base",
            "unknown type",
        ),
        ("intf A extends Lost {x:int;}", "Lost", "unknown type"),
        ("intf A extends Missing<int> {}", "Missing", "unknown type"),
        ("intf A extends int {}", "int", "expected an interface"),
        (
            "intf A { x:int; x:str; }",
            "x",
            "duplicate interface member",
        ),
        (
            "intf A { fn f(n:int):int; func f(n:str):int; }",
            "f",
            "duplicate interface member",
        ),
        (
            "intf A { x:int; fn x():int; }",
            "x",
            "duplicate interface member",
        ),
        (
            "intf X {p:int;} intf Y {p:str;} intf A extends X,Y {}",
            "Y",
            "conflicting interface member",
        ),
        (
            "intf X {p:int;} intf A extends X {fn p():int;}",
            "p",
            "conflicting interface member",
        ),
        (
            "intf X {fn p():int;} intf A extends X {p:int;}",
            "p",
            "conflicting interface member",
        ),
        (
            "intf X<T> {fn p(n:T):int;} intf A extends X<int> {fn p(n:str):int;}",
            "p",
            "conflicting interface member",
        ),
        ("intf A extends B {} intf B extends A {}", "A", "cyclic"),
    ] {
        let d = kyna_sdk::check_detailed(source).unwrap_err();
        assert!(d.message.contains(reason), "{source} {d}");
        assert_eq!(&source[d.start..d.end], origin, "{source}");
    }
}

#[test]
fn reject_incomplete_values_without_widening_aliases() {
    for invalid in [
        "const xs:array<A>=[{x:1},{x:\"bad\"}];",
        "const xs:array<A>=[{x:1},{}];",
        "const xs:array<A>=[{x:1,y:true}];",
        "const xs:array<A>=[{x:1}]; xs.push({x:false});",
        "const v:array<B>=[{x:1,z:2}]; const xs:array<A>=v;",
        "const v:array<B>=[{x:1,z:2}]; const xs:array<array<A>>=[v];",
        "const v:array<int>= [\"bad\"];",
        "const v:array<array<int>=[1];",
        "const bad:array<int>==[1];",
    ] {
        let source = format!("intf A {{x:int;y?:str;}} intf B {{x:int;z:int;}} {invalid}");
        assert!(kyna_sdk::check(&source).is_err(), "{source}");
    }
}

const PROGRAM: &str = r#"intf Filter {include:array<int>; group?:int;}
intf Request {filter:Filter;}
fn empty():Filter {return {include:[]};}
const requests:array<Request>=[{filter:{"include":[]}}];
const ids= requests[0].filter.include;
push(ids,7);
print(len(empty().include),len(ids),ids[0]);
intf Params {limit:int; group?:int;}
fn slot(p:Params):int {var g=p.group; if(g==null){return 0;} return g;}
fn reverse(p:Params):int {const g=p.group; if(null!=g){return g;} return -1;}
const omitted:Params={limit:1};
const present:Params={limit:2,group:7};
present.group=8;
print(slot(omitted),slot(present),reverse(omitted),reverse(present),len(keys(omitted)));
intf Position { x: int; }
intf L extends Position {}
intf R extends Position {}
intf Body<T> extends L,R { value: T; }
intf Actor extends Body<int> { name?: str; }
fn positions():array<Actor>{ return [{x:1,value:2}, {x:3,value:4,name:"b"}]; }
fn first(rows:array<Actor>):int {return rows[0].x;}
const a:array<Actor>=positions();
const b:array<array<Actor>>=[[{x:11,value:4}]];
const pos:Body<int>={x:1,value:5};
print(first([{x: 2,value: 1}]),a[1].value,b[0][0].x,pos.value,3>=2);
"#;

#[test]
fn check_diamond_generics_and_structural_arrays_in_native_and_repl() {
    kyna_sdk::check("intf A{x:int;} intf B{x:int;} const xs:array<B>=[{x:1}];").unwrap();
    kyna_sdk::check(
        "intf A{x:int;} type Named=A; intf Child extends Named {} const obj:Child={x:0};",
    )
    .unwrap();
    for args in [["run", "-"], ["repl", "--no-interactive"]] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(PROGRAM.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success()
                && String::from_utf8_lossy(&out.stdout).contains("0 1 7")
                && String::from_utf8_lossy(&out.stdout).contains("0 8 -1 8 1")
                && String::from_utf8_lossy(&out.stdout).contains("2 4 11 5 true"),
            "{out:?}"
        );
    }
}

#[test]
fn compact_generic_assignments_survive_linking_and_formatting() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("types.ky"), "export intf Box<T>{x:T;}").unwrap();
    let file = dir.path().join("main.ky");
    fs::write(
        &file,
        r#"import type {Box} from "./types.ky";
const a:array<Box<int>>=[{x:1}];
print(a[0].x>=1);
"#,
    )
    .unwrap();
    for args in [&["check"][..], &["fmt"], &["fmt", "--check"], &["check"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_ky"))
            .args(args)
            .arg(&file)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    }
}

#[test]
fn adjacent_assignment_covers_class_fields_and_inferred_bindings() {
    for source in [
        "class Team { public values:array<int>=[1]; }",
        "xs:array<int>=[1];print(xs[0]>=1);",
        "const x:array<array<int>>=[[1]]; print(x[0][0]>=1);",
    ] {
        kyna_sdk::check(source).unwrap();
    }
    let source = "intf X{x:int;} intf Y extends X{x?:int;} const y:Y={};";
    assert!(kyna_sdk::check(source).is_err());
}

#[test]
fn optional_fields_keep_their_write_contract_and_require_guarded_reads() {
    for body in [
        "return p.group;",
        "p.group=null; return 1;",
        "p.group=false; return 1;",
        "var g=p.group; if(g==null){return 0;} g=null; return g;",
        "var g=p.group; if(g!=null){print(g);} return g;",
        "var g=p.group; if(g==null){return 0;} if(p.limit>0){g=null;} return g;",
        "var g=p.group; if(g==null){return 0;} while(true){g=null; break;} return g;",
        "var g=p.group; if(g==null){return 0;} return p.group;",
        "var q:Params={limit:1,group:null}; return 1;",
        "var q:Params={}; return 1;",
    ] {
        let source = format!("intf Params{{limit:int;group?:int;}} fn f(p:Params):int {{{body}}}");
        assert!(kyna_sdk::check(&source).is_err(), "{source}");
    }
}

#[test]
fn contextual_array_fields_reject_invalid_elements_and_existing_aliases() {
    for invalid in [
        "const p:Filter={include:[],group:false};",
        "const p:Filter={include:[false]};",
        "const p:Filter={include:[]}; push(p.include,false);",
        "const ids=[]; const p:Filter={include:ids};",
        "const ids:array<str>=[]; const p:Filter={include:ids};",
        "const p:array<Filter>=[{include:[]},{}];",
        "const p:array<Filter>=[{include:[]},{include:[false]}];",
    ] {
        let source = format!("intf Filter{{include:array<int>;group?:int;}} {invalid}");
        assert!(kyna_sdk::check(&source).is_err(), "{source}");
    }
}
