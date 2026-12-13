use std::process::Command;

#[test]
fn both_cli_names_report_the_workspace_version() {
    for binary in [env!("CARGO_BIN_EXE_ky"), env!("CARGO_BIN_EXE_kyna")] {
        let result = Command::new(binary).arg("--version").output().unwrap();
        assert!(result.status.success(), "{binary}: {result:?}");
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().trim(),
            concat!("ky ", env!("CARGO_PKG_VERSION"))
        );
    }
}
