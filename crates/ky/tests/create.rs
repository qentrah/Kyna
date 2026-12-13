use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn cli(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn success(root: &Path, args: &[&str]) {
    let out = cli(root, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn create_resolves_the_new_projects_dependencies_only() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path();
    fs::write(
        root.join("kyna.toml"),
        "[dependencies]\nbad = { path = 'missing' }",
    )
    .unwrap();
    for (name, template) in [
        ("hello", None),
        ("default-app", Some("default")),
        ("api", Some("backend")),
    ] {
        let mut args = vec!["--no-interactive", "create", name, "--no-git"];
        if let Some(kind) = template {
            args.extend(["--template", kind]);
        }
        success(root, &args);
        let project = root.join(name);
        assert!(project.join("kyna.lock").is_file());
        assert!(!project.join(".git").exists());
        success(&project, &["install", "--locked"]);
        success(&project, &["check"]);
        let manifest: toml::Table = fs::read_to_string(project.join("kyna.toml"))
            .unwrap()
            .parse()
            .unwrap();
        let expected = if name == "api" { "backend" } else { "minimal" };
        assert_eq!(manifest["project"]["template"].as_str(), Some(expected));
    }
    assert!(!root.join("kyna.lock").exists());
    assert!(!root.join(".kyna").exists());
}

#[test]
fn create_rejects_bad_input_without_changing_existing_projects() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path();
    for args in [
        &["create", "--no-interactive"][..],
        &["create", "app", "--template", "unknown"],
    ] {
        assert_eq!(cli(root, args).status.code(), Some(2));
        assert!(!root.join("app").exists());
    }
    let project = root.join("app");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("README.md"), "keep").unwrap();
    let output = cli(root, &["create", "app", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let error: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["diagnostics"][0]["code"], "KPROJECT1001");
    assert_eq!(
        fs::read_to_string(project.join("README.md")).unwrap(),
        "keep"
    );
    assert!(!project.join("kyna.toml").exists());
}

#[test]
fn backend_checks_its_response_contract() {
    let parent = tempfile::tempdir().unwrap();
    success(
        parent.path(),
        &["create", "api", "--template", "backend", "--no-git"],
    );
    let root = parent.path().join("api");
    let health = root.join("src/routes/health.kyna");
    let route = fs::read_to_string(&health).unwrap();
    fs::write(&health, route.replace("\"ok\"", "42")).unwrap();
    let out = cli(&root, &["check", "--json"]);
    assert!(!out.status.success());
    let error: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
    let diagnostic = &error["diagnostics"][0];
    assert_eq!(diagnostic["code"], "KSEM1506");
    assert!(Path::new(diagnostic["file"].as_str().unwrap()).ends_with("src/routes/health.kyna"));
}
