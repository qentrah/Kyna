mod unit;
use std::ffi::OsString;
use unit::normalize;

#[test]
fn option_values_are_opaque_and_stable() {
    for flag in [
        "--metrics-file",
        "--color",
        "--module-path",
        "--source-overlay",
        "--source-name",
        "--diagnostic-format",
    ] {
        let mut args = ["--quiet", flag, "run", "check", "input.ky"].map(OsString::from);
        normalize(&mut args);
        assert_eq!(
            args,
            ["check", "--quiet", flag, "run", "input.ky"].map(OsString::from)
        );
        let first = args.clone();
        normalize(&mut args);
        assert_eq!(args, first);
    }
}

#[test]
fn unknown_option_or_missing_value_is_left_to_parser() {
    for mut args in [
        vec![],
        vec!["--color".into()],
        vec!["--bad".into(), "build".into()],
    ] {
        let old = args.clone();
        normalize(&mut args);
        assert_eq!(args, old);
    }
}

#[cfg(not(test))]
fn main() {
    let mut args = ["--quiet", "--module-path", "run", "check"].map(OsString::from);
    measure("move command", 100000, 5, || {
        normalize(std::hint::black_box(&mut args));
        let n = args[0].len();
        args.rotate_left(1);
        n
    });
}
#[cfg(not(test))]
include!("measure.rs");
