use super::*;

struct Fixture {
    root: PathBuf,
    executable: PathBuf,
    bundle: PathBuf,
    original: Vec<u8>,
    ca: String,
    digest: String,
}

impl Fixture {
    fn new() -> Self {

        let root = std::env::temp_dir().join(format!("a7mc_client_trust_{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("ssl")).unwrap();
        fs::create_dir(root.join("recovery")).unwrap();
        let executable = root.join("RobloxPlayerBeta.exe");
        let bytes = b"owned non-executed Player identity fixture";
        fs::write(&executable, bytes).unwrap();
        let bundle = root.join("ssl/cacert.pem");
        let original =
            b"# retained public vendor CA fixture\n-----BEGIN CERTIFICATE-----\noriginal\n-----END CERTIFICATE-----\n"
                .to_vec();
        fs::write(&bundle, &original).unwrap();
        let key = rcgen::KeyPair::generate().unwrap();
        let ca = rcgen::CertificateParams::default().self_signed(&key).unwrap().pem();
        Self {
            root,
            executable,
            bundle,
            original,
            ca,
            digest: digest(bytes),
        }

    }

    fn lease(&self) -> ClientTrust {

        ClientTrust::prepare(&self.executable, &self.digest, &self.ca).unwrap()

    }
}

impl Drop for Fixture {
    fn drop(&mut self) {

        assert!(self.root.starts_with(std::env::temp_dir()));
        assert!(self.root.file_name().unwrap().to_string_lossy().starts_with("a7mc_client_trust_"));
        checked(&self.root).unwrap();
        fs::remove_dir_all(&self.root).unwrap();

    }
}

#[test]
fn prepare_is_read_only_and_snapshot_precedes_exact_roundtrip() {

    let fixture = Fixture::new();
    let mut lease = fixture.lease();
    assert!(!lease.state().installed);
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);
    assert!(lease.apply().is_err());
    lease.snapshot(&fixture.root.join("recovery")).unwrap();
    assert_eq!(fs::read(fixture.root.join("recovery/original_cacert.pem")).unwrap(), fixture.original);
    assert!(lease.apply().unwrap().installed);
    assert!(fs::read(&fixture.bundle).unwrap().starts_with(&fixture.original));
    assert!(!lease.restore().unwrap().installed);
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);
    assert!(!lease.restore().unwrap().installed);

}

#[test]
fn independent_update_or_identical_replacement_file_is_preserved() {

    let fixture = Fixture::new();
    let mut lease = fixture.lease();
    lease.snapshot(&fixture.root.join("recovery")).unwrap();
    fs::write(&fixture.bundle, b"independent trust update").unwrap();
    assert!(lease.apply().is_err());
    assert_eq!(fs::read(&fixture.bundle).unwrap(), b"independent trust update");
    fs::write(&fixture.bundle, &fixture.original).unwrap();
    lease.apply().unwrap();
    let patched = fs::read(&fixture.bundle).unwrap();
    fs::rename(&fixture.bundle, fixture.root.join("retained.pem")).unwrap();
    fs::write(&fixture.bundle, &patched).unwrap();
    assert!(lease.restore().is_err());
    assert_eq!(fs::read(&fixture.bundle).unwrap(), patched);

}

#[test]
fn partial_append_is_restored_but_foreign_append_is_preserved() {

    let fixture = Fixture::new();
    let mut lease = fixture.lease();
    lease.snapshot(&fixture.root.join("recovery")).unwrap();
    lease.attempted = true;
    let mut partial = fixture.original.clone();
    partial.extend_from_slice(&lease.addition[..19]);
    fs::write(&fixture.bundle, partial).unwrap();
    lease.restore().unwrap();
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);
    lease.apply().unwrap();
    OpenOptions::new().append(true).open(&fixture.bundle).unwrap().write_all(b"foreign append").unwrap();
    let changed = fs::read(&fixture.bundle).unwrap();
    assert!(lease.restore().is_err());
    assert_eq!(fs::read(&fixture.bundle).unwrap(), changed);

}

#[test]
fn executable_hash_private_key_and_modified_recovery_are_rejected() {

    let fixture = Fixture::new();
    assert!(ClientTrust::prepare(&fixture.executable, &"0".repeat(64), &fixture.ca).is_err());
    assert!(ClientTrust::prepare(&fixture.executable, &fixture.digest, "-----BEGIN PRIVATE KEY-----").is_err());
    let mut lease = fixture.lease();
    lease.snapshot(&fixture.root.join("recovery")).unwrap();
    fs::write(fixture.root.join("recovery/original_cacert.pem"), b"changed").unwrap();
    assert!(lease.apply().is_err());
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);

}

#[test]
#[ignore = "explicit read-only Player CA preparation; requires pinned executable and fresh recovery directory"]
fn native_player_ca_preparation_preserves_the_current_bundle() {

    let executable = PathBuf::from(std::env::var_os("A7MC_PROXY_PLAYER_EXE").expect("Pinned Player path is required"));
    let expected = std::env::var("A7MC_PROXY_PLAYER_SHA256").expect("Pinned Player hash is required");
    let recovery =
        PathBuf::from(std::env::var_os("A7MC_PROXY_RECOVERY_DIR").expect("Owned recovery directory is required"));
    let key = rcgen::KeyPair::generate().unwrap();
    let mut params = rcgen::CertificateParams::default();
    params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Constrained(0));
    let ca = params.self_signed(&key).unwrap().pem();
    let mut lease = ClientTrust::prepare(&executable, &expected, &ca).unwrap();
    let before = fs::read(&lease.path).unwrap();
    let proof = lease.snapshot(&recovery).unwrap();
    assert!(!proof.installed);
    assert_eq!(before, fs::read(&lease.path).unwrap());
    assert_eq!(digest(&before), proof.original_sha256);
    assert_eq!(fs::read(recovery.join("original_cacert.pem")).unwrap(), before);
    println!("{}", serde_json::to_string(&proof).unwrap());

}

#[test]
fn persisted_snapshot_recovers_full_or_partial_append_after_memory_owner_is_lost() {

    for partial in [false, true] {

        let fixture = Fixture::new();
        let mut lease = fixture.lease();
        let recovery = fixture.root.join("recovery");
        let state = lease.snapshot(&recovery).unwrap();
        if partial {

            let mut bytes = fixture.original.clone();
            bytes.extend_from_slice(&lease.addition[..11]);
            fs::write(&fixture.bundle, bytes).unwrap();

        } else {
            lease.apply().unwrap();
        }
        drop(lease);
        let mut recovered = ClientTrust::recover(
            &fixture.executable,
            &fixture.digest,
            &recovery,
            state.recovery_sha256.as_deref().unwrap(),
        )
        .unwrap();
        assert!(recovered.attempted);
        recovered.restore().unwrap();
        assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);

    }

}

#[test]
fn recovery_rejects_modified_journal_and_foreign_current_bytes() {

    let fixture = Fixture::new();
    let mut lease = fixture.lease();
    let recovery = fixture.root.join("recovery");
    let state = lease.snapshot(&recovery).unwrap();
    let expected = state.recovery_sha256.as_deref().unwrap();
    assert!(ClientTrust::recover(&fixture.executable, &fixture.digest, &recovery, &"0".repeat(64)).is_err());
    fs::write(&fixture.bundle, b"independent CA content").unwrap();
    assert!(ClientTrust::recover(&fixture.executable, &fixture.digest, &recovery, expected).is_err());
    assert_eq!(fs::read(&fixture.bundle).unwrap(), b"independent CA content");
    fs::write(&fixture.bundle, &fixture.original).unwrap();
    OpenOptions::new()
        .append(true)
        .open(recovery.join("client_trust.json"))
        .unwrap()
        .write_all(b" ")
        .unwrap();
    assert!(ClientTrust::recover(&fixture.executable, &fixture.digest, &recovery, expected).is_err());
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);

}

#[test]
fn player_command_scopes_proxy_environment_without_copying_launch_credentials() {

    let fixture = Fixture::new();
    let lease = fixture.lease();
    let endpoint = "http://127.0.0.1:58443";
    let before = std::env::var_os("HTTPS_PROXY");
    let command = lease.command(endpoint, None).unwrap();
    assert_eq!(Path::new(command.get_program()), fs::canonicalize(&fixture.executable).unwrap());
    assert_eq!(command.get_args().count(), 0);
    let environment = command
        .get_envs()
        .map(|(name, value)| (name.to_string_lossy().to_ascii_lowercase(), value.unwrap().to_str().unwrap()))
        .collect::<std::collections::BTreeMap<_, _>>();
    for name in [
        "ALL_PROXY",
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "all_proxy",
        "https_proxy",
        "http_proxy",
    ] {
        assert_eq!(environment[name.to_ascii_lowercase().as_str()], endpoint);
    }
    assert_eq!(environment["NO_PROXY".to_ascii_lowercase().as_str()], "localhost,127.0.0.1,::1");
    assert_eq!(environment["no_proxy"], "localhost,127.0.0.1,::1");
    assert_eq!(std::env::var_os("HTTPS_PROXY"), before);
    assert!(lease.launch(endpoint, None).is_err());
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);

}

#[test]
fn player_launch_rejects_foreign_or_unbounded_proxy_endpoints() {

    let fixture = Fixture::new();
    let lease = fixture.lease();
    for endpoint in [
        "http://example.com:58443",
        "https://127.0.0.1:58443",
        "http://127.0.0.1:80",
        "http://user@127.0.0.1:58443",
        "http://127.0.0.1:58443/path",
        "http://127.0.0.1:58443/?query",
        "http://127.0.0.1:58443/#fragment",
        "http://[::1]:58443",
    ] {
        assert!(lease.command(endpoint, None).is_err());
    }
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);

}

#[test]
fn player_join_uses_only_the_requested_public_place_id() {

    let fixture = Fixture::new();
    let lease = fixture.lease();
    let endpoint = "http://127.0.0.1:58443";
    let command = lease.command(endpoint, Some(13772394625)).unwrap();
    let args = command.get_args().map(|arg| arg.to_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(args, ["roblox://experiences/start?placeId=13772394625"]);
    assert_eq!(Path::new(command.get_program()), fs::canonicalize(&fixture.executable).unwrap());
    for place_id in [0, 9_007_199_254_740_992, u64::MAX] {
        assert!(lease.command(endpoint, Some(place_id)).is_err());
    }
    assert_eq!(fs::read(&fixture.bundle).unwrap(), fixture.original);

}

#[test]
#[ignore = "approved cold native CA restoration from a pinned persisted snapshot"]
fn native_player_ca_recovery() {

    let executable = PathBuf::from(std::env::var_os("A7MC_PROXY_PLAYER_EXE").expect("Pinned Player path is required"));
    let expected = std::env::var("A7MC_PROXY_PLAYER_SHA256").expect("Pinned Player hash is required");
    let recovery = PathBuf::from(std::env::var_os("A7MC_PROXY_RECOVERY_DIR").expect("Recovery directory is required"));
    let journal = std::env::var("A7MC_PROXY_RECOVERY_SHA256").expect("Pinned recovery hash is required");
    let mut trust = ClientTrust::recover(&executable, &expected, &recovery, &journal).unwrap();
    let result = trust.restore().unwrap();
    assert!(!result.installed);
    assert_eq!(digest(&fs::read(&trust.path).unwrap()), result.original_sha256);
    println!("{}", serde_json::to_string(&result).unwrap());

}
