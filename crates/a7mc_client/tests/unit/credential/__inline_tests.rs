use super::*;

#[test]
fn remembered_license_uses_the_existing_dpapi_contract() {

    let directory =
        std::env::temp_dir().join(format!(
        "a7mc-shared-license-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&directory).unwrap();
    let store = DpapiCredentialStore::at(directory.join("license.v1.bin")).unwrap();
    let license = "0123456789ABCDEF0123456789ABCDEF";

    store.save(license).unwrap();

    let encrypted = fs::read(store.path()).unwrap();
    assert!(encrypted.starts_with(__magic));
    assert!(
        !encrypted
            .windows(license.len())
            .any(|value| value == license.as_bytes())
    );
    assert_eq!(store.load().unwrap().unwrap().as_str(), license);
    store.clear().unwrap();
    assert!(store.load().unwrap().is_none());
    fs::remove_dir_all(directory).unwrap();

}
