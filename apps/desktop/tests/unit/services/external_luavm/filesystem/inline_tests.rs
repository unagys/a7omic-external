use super::*;

#[test]
fn workspace_paths_stay_relative_and_use_bounded_file_types() {

    assert_eq!(
        clean_relative("scripts/test.luau", true, false).unwrap(),
        PathBuf::from("scripts/test.luau")
    );
    assert!(clean_relative("../settings.json", true, false).is_err());
    assert!(clean_relative("folder/../../settings.json", true, false).is_err());
    assert!(clean_relative("C:\\Windows\\win.ini", true, false).is_err());
    assert!(clean_relative("C:Windows\\win.ini", true, false).is_err());
    assert!(clean_relative(r"\\?\C:\Windows\win.ini", true, false).is_err());
    assert!(
        clean_relative(
            r"\\.\GLOBALROOT\Device\HarddiskVolumeShadowCopy1\x.txt",
            true,
            false
        )
        .is_err()
    );
    assert!(clean_relative(r"\??\C:\Windows\win.ini", true, false).is_err());
    assert!(clean_relative("\\\\server\\share\\file.txt", true, false).is_err());
    assert!(clean_relative("/Windows/win.ini", true, false).is_err());
    assert!(clean_relative("state.txt:payload", true, false).is_err());
    assert!(clean_relative("state.txt::$DATA", true, false).is_err());
    assert!(clean_relative("CON.txt", true, false).is_err());
    assert!(clean_relative("nul.JSON", true, false).is_err());
    assert!(clean_relative("NUL .txt", true, false).is_err());
    assert!(clean_relative("folder/COM1.lua", true, false).is_err());
    assert!(clean_relative("folder/COM⁰.lua", true, false).is_err());
    assert!(clean_relative("folder/COM¹.lua", true, false).is_err());
    assert!(clean_relative("folder/LPT⁰.cfg", true, false).is_err());
    assert!(clean_relative("folder/LPT9.cfg", true, false).is_err());
    assert!(clean_relative("CONIN$.txt", true, false).is_err());
    assert!(clean_relative("bad\u{0001}.txt", true, false).is_err());
    assert!(clean_relative("trailing.txt. ", true, false).is_err());
    assert!(clean_relative("payload.exe", true, false).is_err());
    assert!(clean_relative("payload.bat", true, false).is_err());
    assert!(clean_relative("payload.cmd", true, false).is_err());
    assert!(clean_relative("payload.com", true, false).is_err());
    assert!(clean_relative("payload.dll", true, false).is_err());
    assert!(clean_relative("payload.js", true, false).is_err());
    assert!(clean_relative("payload.msi", true, false).is_err());
    assert!(clean_relative("payload.pif", true, false).is_err());
    assert!(clean_relative("payload.ps1", true, false).is_err());
    assert!(clean_relative("payload.reg", true, false).is_err());
    assert!(clean_relative("payload.scr", true, false).is_err());
    assert!(clean_relative("payload.vbs", true, false).is_err());
    assert!(clean_relative("payload.lnk", true, false).is_err());
    assert!(clean_relative("payload.url", true, false).is_err());
    assert!(
        clean_relative("", false, true)
            .unwrap()
            .as_os_str()
            .is_empty()
    );
    assert!(
        reject_reparse_path(
            &std::env::temp_dir().join(format!("a7omic-luavm-path-test-{}", std::process::id()))
        )
        .is_ok()
    );

}

#[test]
fn production_workspace_uses_the_windows_documents_folder() {

    let documents = documents_directory().unwrap();
    let workspace = luavm_workspace_root().unwrap();

    assert!(documents.is_absolute());
    assert_eq!(workspace, documents.join("A7OMIC").join("workspace"));
    assert!(!workspace.to_string_lossy().contains("LOCALAPPDATA"));

}

#[cfg(windows)]
#[test]
fn capability_root_handle_prevents_workspace_replacement() {

    let base =
        std::env::temp_dir().join(format!(
        "a7omic-luavm-cap-root-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let workspace = base.join("workspace");
    let moved = base.join("moved");
    fs::create_dir_all(&base).unwrap();
    let (_, directory) = open_workspace_root(&workspace).unwrap();

    assert!(fs::rename(&workspace, &moved).is_err());
    drop(directory);
    fs::rename(&workspace, &moved).unwrap();

    fs::remove_dir(&moved).unwrap();
    fs::remove_dir(&base).unwrap();

}

#[cfg(windows)]
#[test]
fn workspace_root_cannot_be_a_directory_link() {

    use std::os::windows::fs::symlink_dir;

    let base =
        std::env::temp_dir().join(format!(
        "a7omic-luavm-linked-root-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let outside = base.join("outside");
    let linked = base.join("workspace");
    fs::create_dir_all(&outside).unwrap();
    if let Err(symlink_error) = symlink_dir(&outside, &linked) {

        let junction = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&linked)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(
            junction.status.success(),
            "directory-link fixture failed: {symlink_error}; junction fallback failed: {}",
            String::from_utf8_lossy(&junction.stderr)
        );

    }

    assert!(open_workspace_root(&linked).is_err());

    fs::remove_dir(&linked).unwrap();
    fs::remove_dir(&outside).unwrap();
    fs::remove_dir(&base).unwrap();

}

#[cfg(windows)]
#[test]
fn hard_link_files_are_rejected_after_open() {

    use std::time::{SystemTime, UNIX_EPOCH};

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let base = std::env::temp_dir().join(format!(
        "a7omic-luavm-hard-link-{}-{nonce}",
        std::process::id()
    ));
    let root = base.join("workspace");
    let outside = base.join("outside.txt");
    let linked = root.join("linked.txt");
    fs::create_dir_all(&root).unwrap();
    fs::write(&outside, b"outside").unwrap();
    fs::hard_link(&outside, &linked).unwrap();

    let file = open_existing_no_follow(&linked, false).unwrap();
    assert!(validate_open_file(&file, &root, &linked).is_err());
    drop(file);

    fs::remove_file(&linked).unwrap();
    fs::remove_file(&outside).unwrap();
    fs::remove_dir(&root).unwrap();
    fs::remove_dir(&base).unwrap();

}
