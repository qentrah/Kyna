use super::*;
#[test]
fn numeric_bindings_reject_incompatible_dynamic_values() {
    let mut session = Session::default();
    session
        .submit("var dynamic: any = 3.5; var valid: num = dynamic;")
        .unwrap();
    assert!(session
        .submit("dynamic = true; var invalid: num = dynamic;")
        .is_err());
}

#[test]
fn nullable_bindings_reject_invalid_dynamic_values() {
    let mut session = Session::default();
    session
        .submit("var dynamic: any = 7; var valid: num? = dynamic;")
        .unwrap();
    assert!(session
        .submit("dynamic = false; var invalid: num? = dynamic;")
        .is_err());
    session.submit("var empty: int? = null;").unwrap();
}

#[cfg(feature = "interactive-gui")]
#[test]
fn gui_callbacks_belong_to_the_registering_session() {
    let mut first = Session::default();
    first
        .submit(
            "var hits=0; fn tick():void { hits=hits+1; guiQuit(); } var timer=guiAfter(0,tick);",
        )
        .unwrap();
    Session::default().submit("guiRun();").unwrap();
    assert!(first.globals.get(0) == 0i64.into());
    first.submit("guiRun();").unwrap();
    assert!(first.globals.get(0) == 1i64.into());
}
#[test]
fn submissions_retain_state_without_replaying_previous_effects() {
    let mut s = Session::default();
    s.submit("var hits=0; fn increment():int {hits=hits+1;return hits;}")
        .unwrap();
    s.submit("var first=increment()").unwrap();
    s.submit("var second=increment();").unwrap();
    assert!(s.globals.get(0) == 2i64.into());
    assert!(s.globals.get(1) == 1i64.into());
    assert!(s.globals.get(2) == 2i64.into());
    assert!(s.submit("hits=false;").is_err());
    s.submit("var object={count:hits}").unwrap();
    assert!(rt::member(s.globals.get(3), "count") == 2i64.into());
    assert!(s.submit("error(1);").is_err());
    s.submit("hits=increment();").unwrap();
    assert!(s.globals.get(0) == 3i64.into());
}
#[test]
fn earlier_closures_keep_their_captured_cells() {
    let mut s = Session::default();
    s.submit("fn counter():any {var n=0;fn tick():int {n=n+1;return n;}return tick;}")
        .unwrap();
    s.submit("var f=counter();").unwrap();
    s.submit("var x=f();").unwrap();
    s.submit("x=f();").unwrap();
    assert!(s.globals.get(1) == 2i64.into());
}
