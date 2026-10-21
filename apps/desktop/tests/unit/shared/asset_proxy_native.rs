use super::*;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::GetProcessTimes;
use crate::shared::client_trust::ClientCache;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Input {
    player: PathBuf,
    player_sha256: String,
    user_id: u64,
    #[serde(default)]
    place_id: Option<u64>,
    #[serde(default)]
    replacements: Vec<Replacement>,
    #[serde(default)]
    redirects: Vec<AssetRedirect>,
    #[serde(default)]
    capture_ids: Vec<u64>,
    #[serde(default)]
    cold_cache: bool,
    #[serde(default)]
    avatar_probe: bool,
    #[serde(default)]
    avatar_schema: bool,
    #[serde(default)]
    avatar_source_user: Option<u64>,
    #[serde(default)]
    appearance_query: bool,
    #[serde(default)]
    inventory_probe: bool,
    #[serde(default)]
    inventory_spoof: bool,
}

#[derive(Deserialize)]
struct OwnerFence {
    address: usize,
    expected: u64,
}

#[derive(Deserialize)]
struct SourceProof {
    pid: u32,
    creation: u64,
    player: PathBuf,
    binary_sha256: String,
    offsets_sha256: String,
    place_id: u64,
    user_id: u64,
    verified_local_user_id: u64,
    user_id_address: usize,
    owner_fences: Vec<OwnerFence>,
    child_lists: u64,
    character_or_accessory_lists: u64,
    read_failures: u64,
    process_writes: u64,
    engine_calls: u64,
    script_execution: u64,
}

impl SourceProof {
    fn validate(&self, input: &Input) -> Result<(), String> {

        if self.player != input.player
            || self.binary_sha256 != input.player_sha256
            || Some(self.place_id) != input.place_id
            || Some(self.user_id) != input.avatar_source_user
            || self.verified_local_user_id != self.user_id
            || self.user_id == input.user_id
            || self.child_lists != 1
            || self.character_or_accessory_lists != 0
            || self.read_failures != 0
            || self.process_writes != 0
            || self.engine_calls != 0
            || self.script_execution != 0
            || !(8..=24).contains(&self.owner_fences.len())
        {
            return Err("Source proof does not describe the configured read-only local owner".into());
        }
        let offsets = fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("offsets/__offsets.json"))
            .map_err(|_| "Source offset identity is unavailable")?;
        if format!("{:x}", Sha256::digest(offsets)) != self.offsets_sha256
            || !self
                .owner_fences
                .iter()
                .any(|field| field.address == self.user_id_address && field.expected == self.user_id)
        {
            return Err("Source proof field identity changed".into());
        }
        let mut addresses = std::collections::BTreeSet::new();
        if self.owner_fences.iter().any(|field| field.address < 0x10000 || !addresses.insert(field.address)) {
            return Err("Source proof fields are invalid or duplicated".into());
        }
        Ok(())

    }

    fn check(&self, child: &Child) -> Result<(), String> {

        if child.id() != self.pid {
            return Err("Source proof belongs to another owned child".into());
        }
        let handle = HANDLE(child.as_raw_handle());
        let (mut creation, mut exit, mut kernel, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        // safety: child owns the borrowed live handle throughout each synchronous kernel call.
        unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
            .map_err(|_| "Owned child creation identity is unavailable")?;
        let creation = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
        if creation != self.creation {
            return Err("Owned child creation identity changed".into());
        }
        for _ in 0..2 {
            for field in &self.owner_fences {

                let mut value = [0u8; 8];
                let mut transferred = 0;
                // safety: the output is writable for eight bytes; the kernel validates the remote read range.
                unsafe {
                    ReadProcessMemory(
                        handle,
                        field.address as *const _,
                        value.as_mut_ptr().cast(),
                        value.len(),
                        Some(&mut transferred),
                    )
                }
                .map_err(|_| "Cached local owner field is unreadable")?;
                if transferred != value.len() || u64::from_le_bytes(value) != field.expected {
                    return Err("Cached local owner field changed or was partially read".into());
                }

            }
        }
        Ok(())

    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Replacement {
    asset_id: u64,
    kind: NativeKind,
    path: PathBuf,
    sha256: String,
    #[serde(default)]
    model_report: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum NativeKind {
    Mesh,
    Image,
    Model,
}

fn replacement(input: Replacement) -> AssetReplacement {

    assert!(input.path.is_absolute());
    assert!(fs::metadata(&input.path).unwrap().len() <= max_capture_body as u64);
    let bytes: Arc<[u8]> = Arc::from(fs::read(&input.path).unwrap());
    let kind = match input.kind {

        NativeKind::Mesh => AssetKind::Mesh,
        NativeKind::Image => AssetKind::Image,
        NativeKind::Model => {

            // this opt-in probe accepts only the already decoded, script-free original cap.
            assert_eq!(input.asset_id, 63690008);
            assert_eq!(input.sha256, "7464aaac52fcad5d9233d125dd6551ced40c849630beb3ecf4474e4e4a5bf2b0");
            assert_eq!(format!("{:x}", Sha256::digest(&bytes)), input.sha256);
            assert_eq!(bytes.len(), 4523);
            let report = input.model_report.expect("Pinned model decode receipt is required");
            assert!(report.is_absolute());
            assert!(fs::metadata(&report).unwrap().len() <= 128 * 1024);
            let report = fs::read(report).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(&report)), "ba30922761b85c54163cb03e5142cad41c14ca6aa4d48f1e9859d8ebde097124");
            let report: serde_json::Value = serde_json::from_slice(&report).unwrap();
            assert_eq!(report["source_sha256"], input.sha256);
            assert_eq!(report["source_bytes"], bytes.len());
            assert_eq!(report["instances"], 8);
            assert_eq!(report["script_nodes"], 0);
            assert_eq!(report["property_value_equality_verified"], true);
            return AssetReplacement {
                asset_id: input.asset_id,
                payload: Arc::new(Payload {
                    asset_id: input.asset_id,
                    bytes,
                    mime: "application/octet-stream",
                    kind: "Model",
                    request_type: None,
                    sha256: input.sha256,
                }),
            };

        }

    };
    assert!(input.model_report.is_none());
    AssetReplacement::new(input.asset_id, kind, bytes, &input.sha256).unwrap()

}

#[test]
#[ignore = "approved native Player CA lease and cold launch; requires owned configuration and control directory"]
fn native_player_proxy_session() {

    let directory = PathBuf::from(std::env::var_os("A7MC_PROXY_NATIVE_DIR").expect("Native directory is required"));
    assert!(directory.is_absolute());
    let mut input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    let replacements: Vec<AssetReplacement> =
        std::mem::take(&mut input.replacements).into_iter().map(replacement).collect();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    runtime.block_on(async {

        assert_eq!(usize::from(!input.redirects.is_empty()) + usize::from(input.redirects.is_empty() && !input.capture_ids.is_empty())
            + usize::from(!replacements.is_empty()) + usize::from(input.appearance_query) + usize::from(input.inventory_spoof), 1, "Choose one native proxy mode");
        assert!(!input.avatar_probe || (input.redirects.is_empty() && replacements.is_empty()),
            "Avatar observation cannot replace or redirect resources");
        assert!(!input.avatar_schema || input.avatar_probe, "Avatar schema observation requires its scoped probe");
        assert!(!input.appearance_query || (input.avatar_schema && input.avatar_source_user.is_some()),
            "Production query validation requires a separately verified native source");
        if let Some(source) = input.avatar_source_user {

            assert!(input.avatar_schema && input.cold_cache && source > 0 && source != input.user_id);
            assert_eq!(input.user_id, 2584360064, "The native query experiment has one pinned public target");
            assert_eq!(input.player_sha256, "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe");

        }
        if input.inventory_spoof {
            assert!(input.inventory_probe && input.avatar_probe && !input.appearance_query && input.avatar_source_user.is_none());
        }
        let proxy = if input.inventory_spoof {
            AssetProxy::start_inventory(input.user_id, Arc::new(|| Ok(()))).await.unwrap()
        } else if input.appearance_query {
            AssetProxy::start_appearance(input.user_id, Arc::new(|| Ok(()))).await.unwrap()
        } else if input.redirects.is_empty() && !input.capture_ids.is_empty() {
            AssetProxy::start_capture(input.user_id, std::mem::take(&mut input.capture_ids), Arc::new(|| Ok(())))
                .await
                .unwrap()
        } else if input.redirects.is_empty() {
            AssetProxy::start(input.user_id, replacements).await.unwrap()
        } else {

            assert!(replacements.is_empty(), "Native redirect session cannot mix local replacement modes");
            AssetProxy::start_redirects(
                input.user_id,
                std::mem::take(&mut input.redirects),
                std::mem::take(&mut input.capture_ids),
            )
            .await
            .unwrap()

        };
        proxy.shared.avatar_probe.store(input.avatar_probe, std::sync::atomic::Ordering::Release);
        if input.inventory_probe {

            assert!(input.avatar_probe && !input.appearance_query && input.avatar_source_user.is_none());
            assert!(input.redirects.is_empty() && input.replacements.is_empty());
            proxy.shared.inventory.enable();

        }
        proxy.shared.avatar_query.lock().unwrap().source_user = input.avatar_source_user.unwrap_or_default();
        proxy
            .shared
            .avatar_schema_slots
            .store(if input.avatar_schema { 4 } else { 0 }, std::sync::atomic::Ordering::Release);
        let mut trust = proxy.prepare_client(&input.player, &input.player_sha256).unwrap();
        let recovery = directory.join("recovery");
        fs::create_dir(&recovery).unwrap();
        let snapshot = trust.snapshot(&recovery).unwrap();
        fs::write(directory.join("prepared.json"), serde_json::to_vec_pretty(&snapshot).unwrap()).unwrap();
        let started = Instant::now();
        while !directory.join("launch").exists() {

            assert!(started.elapsed() < Duration::from_secs(600), "Cold launch was not released");
            tokio::time::sleep(Duration::from_millis(200)).await;

        }
        let mut cache = None;
        let mut owned_child = None;
        let mut stop_reason = "not_started";
        let result: Result<(), String> = async {

            if input.cold_cache {

                let lease = ClientCache::prepare()?;
                fs::write(directory.join("cache_prepared.json"), serde_json::to_vec_pretty(&lease.state()).unwrap())
                    .map_err(|_| "Native cache recovery receipt write failed")?;
                cache = Some(lease);
                cache.as_mut().unwrap().isolate()?;

            }
            trust.apply()?;
            let child = Arc::new(Mutex::new(proxy.launch_client(&trust, input.place_id)?));
            owned_child = Some(child.clone());
            let pid = child.lock().map_err(|_| "Player owner is unavailable")?.id();
            let owner = child.clone();
            let source_proof = Arc::new(Mutex::new(None::<SourceProof>));
            let source_guard = source_proof.clone();
            let owner_guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync> = Arc::new(move || {

                let mut child = owner.lock().map_err(|_| "Player owner is unavailable")?;
                if child.try_wait().map_err(|_| "Player exit status is unavailable")?.is_some() {
                    return Err("Owned Player exited".into());
                }
                if let Some(proof) = source_guard.lock().map_err(|_| "Source owner guard is unavailable")?.as_ref() {
                    proof.check(&child)?;
                }
                Ok(())

            });
            proxy.bind(owner_guard.clone())?;
            fs::write(
                directory.join("launched.json"),
                serde_json::to_vec_pretty(&json!({
                "pid": pid, "trust": trust.state(), "proxy": proxy.state()?
            }))
                .unwrap(),
            )
            .map_err(|_| "Native launch receipt write failed")?;
            let started = Instant::now();
            let mut written = BTreeMap::new();
            let mut observed_ids = BTreeMap::new();
            let mut target_enabled = false;
            let mut original_enabled = false;
            loop {

                let state = proxy.state()?;
                fs::write(directory.join("state.json"), serde_json::to_vec_pretty(&state).unwrap())
                    .map_err(|_| "Native state receipt write failed")?;
                let reason = if !state.active {
                    Some("proxy_inactive")
                } else if directory.join("stop").exists() {
                    Some("requested_stop")
                } else if started.elapsed() >= Duration::from_secs(1200) {
                    Some("time_limit")
                } else {
                    None
                };
                if let Some(reason) = reason {

                    stop_reason = reason;
                    break;

                }
                if input.avatar_source_user.is_some() && !target_enabled && directory.join("enable_target").exists() {

                    let marker_path = directory.join("enable_target");
                    let proof_path = directory.join("local_user.json");
                    if fs::metadata(&marker_path).map_err(|_| "Target enable marker is unavailable")?.len() > 65
                        || fs::metadata(&proof_path).map_err(|_| "Source proof is unavailable")?.len() > 64 * 1024
                    {
                        return Err("Target enable input exceeds its bound".into());
                    }
                    let marker = fs::read_to_string(marker_path).map_err(|_| "Target enable marker read failed")?;
                    let bytes = fs::read(proof_path).map_err(|_| "Source proof read failed")?;
                    let hash = format!("{:x}", Sha256::digest(&bytes));
                    if marker.trim() != hash {
                        return Err("Target enable marker does not identify the source proof".into());
                    }
                    let proof: SourceProof =
                        serde_json::from_slice(&bytes).map_err(|_| "Source proof schema is invalid")?;
                    proof.validate(&input)?;
                    {

                        let owner = child.lock().map_err(|_| "Player source owner is unavailable")?;
                        proof.check(&owner)?;

                    }
                    *source_proof.lock().map_err(|_| "Source proof guard is unavailable")? = Some(proof);
                    check_owner(&proxy.shared)?;
                    if input.appearance_query {

                        proxy.arm_appearance(input.avatar_source_user.unwrap(), owner_guard.clone())?;
                        proxy.shared.avatar_schema_slots.store(4, std::sync::atomic::Ordering::Release);

                    } else {
                        avatar_transport::enable_target(&proxy.shared)?;
                    }
                    fs::write(
                        directory.join("target_enabled.json"),
                        serde_json::to_vec_pretty(&json!({
                        "pid": pid, "sourceProofSha256": hash, "nativeSourceQueryMatched": true,
                        "cachedOwnerGuard": true, "targetQueryEnabled": true,
                        "processWrites": 0, "engineCalls": 0, "fullAvatarVerified": false
                    }))
                        .unwrap(),
                    )
                    .map_err(|_| "Target enable receipt write failed")?;
                    target_enabled = true;

                }
                if input.appearance_query
                    && target_enabled
                    && !original_enabled
                    && directory.join("restore_source").exists()
                {

                    let phase = proxy.restore_appearance()?;
                    proxy.shared.avatar_schema_slots.store(4, std::sync::atomic::Ordering::Release);
                    fs::write(
                        directory.join("original_enabled.json"),
                        serde_json::to_vec_pretty(&json!({
                        "pid": pid, "appearance": phase, "processWrites": 0, "engineCalls": 0,
                        "characterRestorationVerified": false
                    }))
                        .unwrap(),
                    )
                    .map_err(|_| "Original query phase receipt write failed")?;
                    original_enabled = true;

                }
                let ids = {

                    let routes = proxy.shared.routes.lock().map_err(|_| "Native route observations are unavailable")?;
                    let mut ids = BTreeMap::<u64, usize>::new();
                    for id in routes.owners.values() {
                        *ids.entry(*id).or_default() += 1;
                    }
                    ids

                };
                if ids != observed_ids {

                    fs::write(directory.join("route_ids.json"), serde_json::to_vec_pretty(&ids).unwrap())
                        .map_err(|_| "Native route ID receipt write failed")?;
                    observed_ids = ids;

                }
                if format!("{:x}", Sha256::digest(fs::read(&trust.state().path).map_err(|_| "Player CA health read failed")?)) != trust.state().patched_sha256
                {
                    return Err("Player CA changed after the scoped proxy launch".into());
                }
                let mut captures = Vec::new();
                for asset in proxy.captured()? {

                    let filename = format!("asset_{}_{}.bin", asset.asset_id, asset.variant);
                    let key = (asset.asset_id, asset.variant.clone());
                    if let Some(hash) = written.get(&key) {
                        if hash != &asset.sha256 {
                            return Err("A retained native capture changed".into());
                        }
                    } else {

                        use std::io::Write;
                        let mut file = fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(directory.join(&filename))
                            .map_err(|_| "Native capture path is occupied or unavailable")?;
                        file.write_all(&asset.bytes).map_err(|_| "Native capture write failed")?;
                        file.sync_all().map_err(|_| "Native capture flush failed")?;
                        written.insert(key, asset.sha256.clone());

                    }
                    captures.push(json!({"assetId":asset.asset_id,"sha256":asset.sha256,"bytes":asset.bytes.len(),
                        "requests":asset.requests,"filename":filename,"variant":asset.variant,
                        "mime":asset.mime,"encoding":asset.encoding}));

                }
                fs::write(directory.join("captured.json"), serde_json::to_vec_pretty(&captures).unwrap())
                    .map_err(|_| "Native capture receipt write failed")?;
                if input.inventory_probe {

                    fs::write(
                        directory.join("catalog_state.json"),
                        serde_json::to_vec_pretty(&proxy.shared.catalog.state()).unwrap(),
                    )
                    .map_err(|_| "Native catalog state write failed")?;
                    fs::write(
                        directory.join("inventory_records.json"),
                        serde_json::to_vec_pretty(&proxy.shared.inventory.snapshot()?).unwrap(),
                    )
                    .map_err(|_| "Native inventory record write failed")?;

                }
                tokio::time::sleep(Duration::from_secs(1)).await;

            }
            Ok(())

        }
        .await;
        let mut child_exit_code = None;
        let close: Result<(), String> = (|| {

            if let Some(child) = owned_child {

                let mut child = child.lock().map_err(|_| "Owned Player token is unavailable")?;
                if child.try_wait().map_err(|_| "Owned Player exit state is unavailable")?.is_none() {
                    child.kill().map_err(|_| "Owned Player could not be stopped")?;
                }
                child_exit_code = child.wait().map_err(|_| "Owned Player exit could not be confirmed")?.code();

            }
            Ok(())

        })();
        let shared = proxy.shared.clone();
        proxy.stop().await.unwrap();
        let mut final_state = shared.state.lock().unwrap().clone();
        final_state.appearance = shared.appearance.as_ref().map(|query| query.state().unwrap());
        if input.inventory_probe {

            fs::write(
                directory.join("catalog_state.json"),
                serde_json::to_vec_pretty(&shared.catalog.state()).unwrap(),
            )
            .unwrap();
            fs::write(
                directory.join("inventory_records.json"),
                serde_json::to_vec_pretty(&shared.inventory.snapshot().unwrap()).unwrap(),
            )
            .unwrap();

        }
        fs::write(directory.join("state.json"), serde_json::to_vec_pretty(&final_state).unwrap()).unwrap();
        let restored = trust.restore();
        let cache_restored = cache.as_mut().map(ClientCache::restore).transpose();
        fs::write(
            directory.join("result.json"),
            serde_json::to_vec_pretty(&json!({
            "session": result, "close": close, "restore": restored, "cacheRestore": cache_restored,
            "stopReason": stop_reason, "childExitCode": child_exit_code,
            "nativeImageLoaded": false, "fullAvatarVerified": false
        }))
            .unwrap(),
        )
        .unwrap();
        result.unwrap();
        close.unwrap();
        restored.unwrap();
        cache_restored.unwrap();

    });

}
