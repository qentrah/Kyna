use std::{fs, process::Command};

#[test]
fn sqlite_native_and_interactive_calls_share_persistent_rows_and_roll_back() {
    let dir = tempfile::tempdir().unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let program = include_str!("../../../examples/backend/sqlite.kyna");
    let file = dir.path().join("main.ky");
    fs::write(
        &file,
        format!(
            r#"{program}
try {{
    db.transaction(file, [
        {{sql: "INSERT INTO docks VALUES (2, ?1)", params: ["duplicate"]}},
        {{sql: "INSERT INTO docks VALUES (1, ?1)", params: ["conflict"]}}
    ]);
}} catch (e) {{ print(e.code); }}
print(db.query(file, "SELECT count(*) AS n FROM docks").rows[0].n);
"#
        ),
    )
    .unwrap();
    let result = Command::new(cli)
        .current_dir(dir.path())
        .arg("run")
        .arg(&file)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&result.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["O'Brien", "KDB2001", "1"]
    );
    let url = format!("sqlite:{}", dir.path().join("harbor.db").display());
    let literal = serde_json::to_string(&url).unwrap();
    let mut session = kyna_sdk::Session::default();
    session
        .submit(&format!(r#"include db; const file = {literal};"#))
        .unwrap();
    session.submit(r#"const r = db.transaction(file, [ {sql:"SELECT name FROM docks WHERE id = ?1", params:[1]} ]); if (r.results[0].rows[0].name != "O'Brien") { throw 1; }"#).unwrap();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut reader = kyna_sdk::Session::default();
                reader.submit(&format!(r#"if (db.query({literal}, "SELECT count(*) AS n FROM docks").rows[0].n != 1) {{ throw 1; }}"#)).unwrap();
            });
        }
    });
}
