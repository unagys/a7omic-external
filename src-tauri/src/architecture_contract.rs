use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).expect("source directory must be readable") {
            let path = entry.expect("source entry must be readable").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files
}

fn is_test_source(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    name == "tests.rs"
        || name.ends_with("_tests.rs")
        || matches!(name, "architecture_contract.rs" | "security_contract.rs")
        || path
            .components()
            .any(|component| component.as_os_str() == "tests")
}

#[test]
fn source_files_stay_within_architecture_line_limits() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("src");
    let mut entry_offenders = Vec::new();
    let mut domain_offenders = Vec::new();
    let mut files = rust_files(&root);
    files.push(manifest.join("build.rs"));

    for path in files {
        let source = fs::read_to_string(&path).expect("Rust source must be readable");
        let lines = source.lines().count();
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        let entry = matches!(name, "mod.rs" | "lib.rs" | "main.rs" | "build.rs");
        if entry && lines > 150 {
            entry_offenders.push((path, lines));
        } else if !entry && !is_test_source(&path) && lines > 400 {
            domain_offenders.push((path, lines));
        }
    }

    assert!(
        entry_offenders.is_empty(),
        "crate and module entries must stay at or below 150 lines: {entry_offenders:?}"
    );
    assert!(
        domain_offenders.is_empty(),
        "production domain files must stay at or below 400 lines: {domain_offenders:?}"
    );
}

#[test]
fn generated_offsets_are_the_only_source_include() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let contract = root.join("architecture_contract.rs");
    let offenders = rust_files(&root)
        .into_iter()
        .filter(|path| path != &contract)
        .filter_map(|path| {
            let source = fs::read_to_string(&path).expect("Rust source must be readable");
            source.contains("include!(").then_some((path, source))
        })
        .filter(|(path, source)| {
            path != &root.join("platform").join("offsets.rs")
                || !source.contains("include!(concat!(env!(\"OUT_DIR\"), \"/__offsets.rs\"));")
        })
        .map(|(path, _)| path)
        .collect::<Vec<_>>();

    assert!(
        offenders.is_empty(),
        "source include! is forbidden: {offenders:?}"
    );
}

#[test]
fn services_never_depend_on_games() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("services");
    for path in rust_files(&root) {
        let source = fs::read_to_string(&path).expect("service source must be readable");
        assert!(
            !source.contains("crate::games"),
            "service imports a game domain: {path:?}"
        );
    }
}

#[test]
fn app_reaches_profiles_through_runtime_only() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("app");
    for path in rust_files(&root) {
        let source = fs::read_to_string(&path).expect("app source must be readable");
        assert!(
            !source.contains("crate::games"),
            "app imports a game domain directly: {path:?}"
        );
    }
}

#[test]
fn runtime_has_no_profile_specific_branching() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("runtime");
    for path in rust_files(&root) {
        let source = fs::read_to_string(&path).expect("runtime source must be readable");
        assert!(
            !source.contains("GameProfile::"),
            "runtime branches on a concrete game profile: {path:?}"
        );
    }
}

#[test]
fn production_games_never_depend_on_runtime_or_tauri() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("games");
    for path in rust_files(&root)
        .into_iter()
        .filter(|path| path.file_name().is_none_or(|name| name != "tests.rs"))
    {
        let source = fs::read_to_string(&path).expect("game source must be readable");
        assert!(
            !source.contains("crate::runtime")
                && !source.contains("crate::app")
                && !source.contains("tauri::"),
            "game production code reaches an outer layer: {path:?}"
        );
    }
}
