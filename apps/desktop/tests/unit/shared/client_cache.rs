use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {

        let root = std::env::temp_dir().join(format!("a7mc_cache_fixture_{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("rbx-storage.db"), b"original database fixture").unwrap();
        fs::write(root.join("rbx-storage.id"), b"original identifier fixture").unwrap();
        fs::create_dir(root.join("rbx-storage")).unwrap();
        fs::write(root.join("rbx-storage/original"), b"retained cached resource").unwrap();
        fs::write(root.join("unrelated"), b"independent content").unwrap();
        Self { root }

    }
}

impl Drop for Fixture {
    fn drop(&mut self) {

        assert!(self.root.starts_with(std::env::temp_dir()));
        assert!(self.root.file_name().unwrap().to_string_lossy().starts_with("a7mc_cache_fixture_"));
        checked(&self.root).unwrap();
        fs::remove_dir_all(&self.root).unwrap();

    }
}

#[test]
fn cold_cache_roundtrip_retains_original_identity_and_new_session_files() {

    let fixture = Fixture::new();
    let original = fingerprint(&fixture.root.join("rbx-storage.db")).unwrap();
    let mut lease = ClientCache::capture(&fixture.root, Arc::new(|| Ok(()))).unwrap();
    assert!(!lease.state().isolated);
    assert_eq!(fingerprint(&fixture.root.join("rbx-storage.db")).unwrap(), original);
    assert!(lease.isolate().unwrap().isolated);
    assert!(!fixture.root.join("rbx-storage.db").exists());
    assert!(!fixture.root.join("rbx-storage").exists());
    fs::write(fixture.root.join("rbx-storage.db"), b"fresh database fixture").unwrap();
    fs::write(fixture.root.join("rbx-storage.db-wal"), b"fresh wal fixture").unwrap();
    fs::create_dir(fixture.root.join("rbx-storage")).unwrap();
    fs::write(fixture.root.join("rbx-storage/fresh"), b"new resource").unwrap();
    let state = lease.restore().unwrap();
    assert!(state.restored);
    assert_eq!(fingerprint(&fixture.root.join("rbx-storage.db")).unwrap(), original);
    assert_eq!(fs::read(fixture.root.join("rbx-storage/original")).unwrap(), b"retained cached resource");
    assert_eq!(fs::read(Path::new(&state.backup).join("rbx-storage.db.fresh")).unwrap(), b"fresh database fixture");
    assert_eq!(fs::read(Path::new(&state.backup).join("rbx-storage.fresh/fresh")).unwrap(), b"new resource");
    assert!(!fixture.root.join("rbx-storage.db-wal").exists());
    assert_eq!(fs::read(fixture.root.join("unrelated")).unwrap(), b"independent content");
    assert!(lease.restore().unwrap().restored);

}

#[test]
fn live_owner_record_changes_and_backup_collisions_do_not_overwrite_files() {

    let fixture = Fixture::new();
    let closed = Arc::new(AtomicBool::new(true));
    let guard = closed.clone();
    let mut lease = ClientCache::capture(
        &fixture.root,
        Arc::new(move || {
            if guard.load(Ordering::Acquire) {
                Ok(())
            } else {
                Err("player running".into())
            }
        }),
    )
    .unwrap();
    closed.store(false, Ordering::Release);
    assert!(lease.isolate().is_err());
    assert!(fixture.root.join("rbx-storage.db").exists());
    closed.store(true, Ordering::Release);
    let destination = Path::new(&lease.state.backup).join("rbx-storage.db");
    fs::write(&destination, b"independent occupied destination").unwrap();
    assert!(lease.isolate().is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"independent occupied destination");
    assert_eq!(fs::read(fixture.root.join("rbx-storage.db")).unwrap(), b"original database fixture");

}

#[test]
fn damaged_recovery_record_and_changed_original_are_preserved() {

    let fixture = Fixture::new();
    let mut lease = ClientCache::capture(&fixture.root, Arc::new(|| Ok(()))).unwrap();
    lease.isolate().unwrap();
    let saved = Path::new(&lease.state.backup).join("rbx-storage.db");
    fs::write(&saved, b"independent changed original cache").unwrap();
    assert!(lease.restore().is_err());
    assert_eq!(fs::read(&saved).unwrap(), b"independent changed original cache");
    fs::write(Path::new(&lease.state.backup).join("lease.json"), b"changed record").unwrap();
    assert!(lease.restore().is_err());
    assert!(!fixture.root.join("rbx-storage.db").exists());

}

#[test]
fn recorded_cache_lease_recovers_after_losing_the_live_owner() {

    let fixture = Fixture::new();
    let original = fingerprint(&fixture.root.join("rbx-storage.db")).unwrap();
    let mut lease = ClientCache::capture(&fixture.root, Arc::new(|| Ok(()))).unwrap();
    let state = lease.isolate().unwrap();
    drop(lease);
    fs::write(fixture.root.join("rbx-storage.db"), b"new session database").unwrap();
    assert!(ClientCache::recover_with(Path::new(&state.backup), &"0".repeat(64), Arc::new(|| Ok(()))).is_err());
    let mut recovered =
        ClientCache::recover_with(Path::new(&state.backup), &state.record_sha256, Arc::new(|| Ok(()))).unwrap();
    assert!(recovered.restore().unwrap().restored);
    assert_eq!(fingerprint(&fixture.root.join("rbx-storage.db")).unwrap(), original);
    assert_eq!(fs::read(Path::new(&state.backup).join("rbx-storage.db.fresh")).unwrap(), b"new session database");

}

#[test]
fn unused_and_completed_cache_leases_preserve_independent_later_files() {

    let fixture = Fixture::new();
    let mut lease = ClientCache::capture(&fixture.root, Arc::new(|| Ok(()))).unwrap();
    fs::write(fixture.root.join("rbx-storage.db-journal"), b"independent late journal").unwrap();
    let state = lease.restore().unwrap();
    assert!(state.restored);
    assert_eq!(fs::read(fixture.root.join("rbx-storage.db-journal")).unwrap(), b"independent late journal");
    drop(lease);
    fs::write(fixture.root.join("rbx-storage.db"), b"independent later database update").unwrap();
    let mut recovered =
        ClientCache::recover_with(Path::new(&state.backup), &state.record_sha256, Arc::new(|| Ok(()))).unwrap();
    assert!(recovered.restore().unwrap().restored);
    assert_eq!(fs::read(fixture.root.join("rbx-storage.db")).unwrap(), b"independent later database update");

}
