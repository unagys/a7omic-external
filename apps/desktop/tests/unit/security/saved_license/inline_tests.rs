use std::fs;
use std::path::Path;

use super::*;

#[test]
fn tauri_and_bootstrapper_share_the_saved_license_format() {

    let directory =
        std::env::temp_dir().join(format!(
        "fatomic-saved-license-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let path = directory.join("license.v1.bin");
    let license = "0123456789ABCDEF0123456789ABCDEF";
    fs::create_dir_all(&directory).unwrap();

    let store = DpapiCredentialStore::at(&path).unwrap();
    store.save(license).unwrap();

    let encrypted = fs::read(&path).unwrap();
    assert!(
        !encrypted
            .windows(license.len())
            .any(|window| window == license.as_bytes())
    );
    assert_eq!(load_from(&path).unwrap().unwrap().as_str(), license);

    clear_at(&path).unwrap();
    assert!(load_from(&path).unwrap().is_none());
    fs::remove_dir(&directory).unwrap();

}

fn load_from(path: &Path) -> Result<Option<Zeroizing<String>>, String> {

    DpapiCredentialStore::at(path).map_err(load_error)?.load().map_err(load_error)

}

fn clear_at(path: &Path) -> Result<(), String> {

    DpapiCredentialStore::at(path).map_err(clear_error)?.clear().map_err(clear_error)

}
