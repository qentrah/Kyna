use kyna_sdk::{
    host::{HostType as T, Null, Value},
    Session,
};
use std::{cell::RefCell, rc::Rc};

#[test]
fn checked_host_functions_work_across_submissions_and_can_call_kyna() {
    let values = Rc::new(RefCell::new(Vec::new()));
    let out = values.clone();
    let mut session = Session::default();
    session
        .register_host_function("record", &[T::Int], T::Void, move |_, args| {
            let [Value::Int(n)] = args else {
                panic!("argument contract failed")
            };
            out.borrow_mut().push(*n);
            Ok(Null.into())
        })
        .unwrap();
    session
        .register_host_function("callTwice", &[T::Any, T::Int], T::Int, |context, args| {
            let first = context.call(args[0].clone(), vec![args[1].clone()])?;
            context.call(args[0].clone(), vec![first])
        })
        .unwrap();
    session
        .submit("fn inc(x:int):int { return x+1; } var f=record; f(callTwice(inc,40));")
        .unwrap();
    session
        .register_host_function("later", &[], T::Int, |_, _| Ok(9i64.into()))
        .unwrap();
    session.submit("f(later());").unwrap();
    assert_eq!(&*values.borrow(), &[42, 9]);
    assert!(session.submit("record(false);").is_err());
    assert!(session.submit("record();").is_err());
    assert!(session.submit("var bad:any=false; record(bad);").is_err());
    assert!(session
        .register_host_function("inc", &[], T::Void, |_, _| Ok(Null.into()))
        .is_err());
    assert!(session
        .register_host_function("len", &[], T::Void, |_, _| Ok(Null.into()))
        .is_err());
    assert!(Session::default().submit("record(1);").is_err());
}

#[test]
fn host_errors_and_wrong_return_types_reach_kyna_handlers() {
    let mut s = Session::default();
    s.register_host_function("readInput", &[], T::Int, |_, _| {
        Err("input is unavailable".into())
    })
    .unwrap();
    s.register_host_function("badResult", &[], T::Int, |_, _| Ok(false.into()))
        .unwrap();
    assert!(s
        .submit("readInput();")
        .unwrap_err()
        .contains("input is unavailable"));
    assert!(s
        .submit("badResult();")
        .unwrap_err()
        .contains("expected 'int'"));
    s.register_host_function("crash", &[], T::Void, |_, _| panic!("host failure"))
        .unwrap();
    assert!(s
        .submit("crash();")
        .unwrap_err()
        .contains("host function 'crash' panicked"));
    s.submit(r#"var caught=false; try {readInput();} catch(e) {caught=true;} if(!caught){throw "host failure was lost";}"#).unwrap();
}

#[test]
fn retained_callbacks_cannot_execute_with_another_sessions_globals() {
    let previous = Rc::new(RefCell::new(None));
    let store = previous.clone();
    let mut original = Session::default();
    original
        .register_host_function("retain", &[T::Any], T::Void, move |_, args| {
            *store.borrow_mut() = Some(args[0].clone());
            Ok(Null.into())
        })
        .unwrap();
    original
        .submit("var secret=7; fn read():int {return secret;} retain(read);")
        .unwrap();
    drop(original);
    let mut next = Session::default();
    next.register_host_function("recall", &[], T::Any, move |_, _| {
        Ok(previous.borrow().as_ref().unwrap().clone())
    })
    .unwrap();
    assert!(next
        .submit("var secret=10; var f=recall(); f();")
        .unwrap_err()
        .contains("different Kyna session"));
}
