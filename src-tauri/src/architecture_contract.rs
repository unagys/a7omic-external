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
        || name.ends_with(".tests.rs")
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
        let entry = matches!(name, "lib.rs" | "main.rs" | "build.rs");
        let game_owner = path.starts_with(root.join("games")) && name.ends_with(".services.rs");
        let domain_limit = if game_owner {
            12_000
        } else if path.starts_with(root.join("services")) || name.ends_with(".services.rs") {
            900
        } else {
            400
        };
        if entry && lines > 150 {
            entry_offenders.push((path, lines));
        } else if !entry && !is_test_source(&path) && lines > domain_limit {
            domain_offenders.push((path, lines));
        }
    }

    assert!(
        entry_offenders.is_empty(),
        "crate and module entries must stay at or below 150 lines: {entry_offenders:?}"
    );
    assert!(
        domain_offenders.is_empty(),
        "production domains must stay at or below 400 lines, 900 for shared services, or 12000 for game feature owners with colocated tests: {domain_offenders:?}"
    );
}

#[test]
fn source_includes_are_limited_to_generated_offsets_and_game_owners() {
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
            let offsets = path == &root.join("platform").join("offsets.rs")
                && source.contains("include!(concat!(env!(\"OUT_DIR\"), \"/__offsets.rs\"));");
            let district = path == &root.join("games").join("violence_district.rs")
                && source
                    .lines()
                    .filter(|line| line.contains("include!("))
                    .all(|line| {
                        line.starts_with("include!(\"violence_district/")
                            && line.ends_with(".services.rs\");")
                    });
            !offsets && !district
        })
        .map(|(path, _)| path)
        .collect::<Vec<_>>();

    assert!(
        offenders.is_empty(),
        "source include! must belong to generated offsets or a Violence District feature owner: {offenders:?}"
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
    for path in rust_files(&root)
        .into_iter()
        .filter(|path| !is_test_source(path))
    {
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
        .filter(|path| !is_test_source(path))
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

#[test]
fn universal_backend_keeps_shared_ownership_seams() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let universal = root.join("games").join("universal");

    for path in [
        universal.join("combat.services.rs"),
        universal.join("targeting.services.rs"),
        universal.join("visuals.services.rs"),
        universal.join("scene.services.rs"),
        root.join("games").join("esp.rs"),
        root.join("shared").join("render.rs"),
    ] {
        assert!(path.exists(), "owned backend module is missing: {path:?}");
    }

    for path in [
        universal.join("central_icons.rs"),
        universal.join("drawing_helpers.rs"),
        universal.join("engine").join("esp.rs"),
        universal.join("engine").join("esp_shapes.rs"),
        universal.join("engine").join("combat_v2.rs"),
        universal.join("engine").join("combat_dispatcher.rs"),
        universal.join("engine").join("exact_scene.rs"),
        universal.join("engine").join("mesh_asset.rs"),
        root.join("games").join("esp_geometry.rs"),
    ] {
        assert!(!path.exists(), "legacy backend path returned: {path:?}");
    }

    let contract = root.join("architecture_contract.rs");
    for (needle, owner) in [
        (
            "fn unix_ms(",
            root.join("shared").join("timing.services.rs"),
        ),
        (
            "fn parse_color(",
            root.join("shared").join("render").join("color.rs"),
        ),
        (
            "fn with_alpha(",
            root.join("shared").join("render").join("color.rs"),
        ),
    ] {
        let owners = rust_files(&root)
            .into_iter()
            .filter(|path| path != &contract)
            .filter(|path| {
                fs::read_to_string(path)
                    .expect("Rust source must be readable")
                    .contains(needle)
            })
            .collect::<Vec<_>>();
        assert_eq!(owners, vec![owner], "shared helper has multiple owners");
    }
}

#[test]
fn archived_v1_is_not_part_of_the_active_product() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let project = manifest
        .parent()
        .expect("Tauri crate must live under the project root");
    let archive = project.join("archive").join("game_profiles_v1");

    assert!(archive.join("src").is_dir(), "V1 UI archive is missing");
    assert!(
        archive.join("src-tauri").join("src").join("games").is_dir(),
        "V1 Rust archive is missing"
    );
    assert!(
        !project.join("src").exists(),
        "root V1 UI must not remain active"
    );
    let blade_ball = manifest.join("src").join("games").join("bladeball");
    assert!(
        blade_ball.join("ability_esp.services.rs").is_file(),
        "Blade Ball Ability ESP belongs to V2 and must remain active"
    );
    assert!(
        blade_ball.join("auto_parry.services.rs").is_file(),
        "Blade Ball Auto Parry belongs to V2 and must remain active"
    );
    for archived_feature in ["ball", "combat", "ranked_tracker", "recorder"] {
        assert!(
            !blade_ball.join(archived_feature).exists(),
            "Blade Ball V1 feature must stay archive-only: {archived_feature}"
        );
    }
    assert!(
        manifest
            .join("src")
            .join("games")
            .join("violence_district")
            .is_dir(),
        "active Violence District Rust must remain in the normalized snake_case path"
    );
    assert!(
        !manifest
            .join("src")
            .join("games")
            .join("violence-district")
            .exists(),
        "Violence District must not use the legacy hyphenated path"
    );

    let package = fs::read_to_string(project.join("package.json"))
        .expect("root package manifest must be readable");
    assert!(
        package.contains("--cwd v2_ui_beta"),
        "root frontend scripts must delegate to V2"
    );
    let tauri = fs::read_to_string(manifest.join("tauri.conf.json"))
        .expect("Tauri config must be readable");
    assert!(
        tauri.contains("../v2_ui_beta/dist"),
        "Tauri must package the V2 frontend"
    );
}

#[test]
fn tauri_packages_the_compiled_a7mc_core() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tauri = fs::read_to_string(manifest.join("tauri.conf.json"))
        .expect("Tauri config must be readable");

    assert!(
        tauri.contains("assets/a7mc/releases/*/core.bin"),
        "A7MC login will report CLIENT_NOT_CONFIGURED when the compiled core is not packaged"
    );
}

#[test]
fn blade_ball_counter_clock_starts_at_process_entry() {
    let entry = include_str!("lib.rs").replace("\r\n", "\n");

    assert!(entry.contains("pub fn run() {\n\n    let _ = shared::time::started();\n"));
}
