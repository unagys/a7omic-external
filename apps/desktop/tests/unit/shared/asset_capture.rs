use super::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use serde_json::json;
use windows::Win32::Foundation::{FILETIME, HANDLE, STILL_ACTIVE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
};

use crate::offsets;
use crate::process::{ProcessError, ProcessIo, read_value};
use crate::sdk::Instance;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    player: PathBuf,
    player_sha256: String,
    ca_sha256: String,
    user_id: u64,
    place_id: u64,
    asset_ids: Vec<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    pid: u32,
    creation: u64,
    module_base: usize,
}

struct OffsetScope(usize);

impl OffsetScope {
    fn select(hash: &str) -> Result<Self, String> {

        let version = offsets::version_for_binary_sha256(hash).ok_or("Capture binary has no supported layout")?;
        let index = offsets::version_index(version).ok_or("Capture layout index is unavailable")?;
        let scope = Self(offsets::active_index());
        offsets::activate_version(index);
        Ok(scope)

    }
}

impl Drop for OffsetScope {
    fn drop(&mut self) {

        offsets::activate_version(self.0);

    }
}

struct Reader {
    handle: OwnedHandle,
    creation: u64,
    reads: AtomicUsize,
    bytes: AtomicUsize,
}

impl Reader {
    fn check(&self) -> Result<(), String> {

        let handle = HANDLE(self.handle.as_raw_handle());
        let (mut birth, mut exit, mut kernel, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let mut code = 0;
        // safety: the query handle is owned and outputs reference initialized local storage.
        unsafe {

            GetProcessTimes(handle, &mut birth, &mut exit, &mut kernel, &mut user)
                .map_err(|error| error.to_string())?;
            GetExitCodeProcess(handle, &mut code).map_err(|error| error.to_string())?;

        }
        let birth = (u64::from(birth.dwHighDateTime) << 32) | u64::from(birth.dwLowDateTime);
        if birth != self.creation || code != STILL_ACTIVE.0 as u32 {
            return Err("Capture process identity changed".into());
        }
        Ok(())

    }
}

impl ProcessIo for Reader {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.check().map_err(ProcessError::Identity)?;
        if address < 0x10000
            || buffer.len() > 64 * 1024
            || address.checked_add(buffer.len()).is_none_or(|end| end >= 0x8000_0000_0000)
            || self.reads.fetch_add(1, Ordering::Relaxed) >= 100_000
            || self.bytes.fetch_add(buffer.len(), Ordering::Relaxed) + buffer.len() > 4 * 1024 * 1024
        {
            return Err(ProcessError::Identity("Capture identity read budget exceeded".into()));
        }
        let mut transferred = 0;
        // safety: the read-only handle is owned and the destination spans exactly buffer.len() bytes.
        unsafe {
            ReadProcessMemory(
                HANDLE(self.handle.as_raw_handle()),
                address as *const _,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                Some(&mut transferred),
            )?;
        }
        if transferred != buffer.len() {
            return Err(ProcessError::PartialTransfer { address, actual: transferred, expected: buffer.len() });
        }
        Ok(())

    }
}

#[derive(Clone, Copy, Serialize)]
struct Pin {
    base: usize,
    fake: usize,
    model: usize,
    players: usize,
    player: usize,
    network: usize,
    replicator: usize,
    user_id: u64,
    place_id: u64,
}

impl Pin {
    fn check(&self, reader: &dyn ProcessIo) -> Result<(), String> {

        if [
            self.base,
            self.fake,
            self.model,
            self.players,
            self.player,
            self.network,
            self.replicator,
        ]
        .iter()
        .any(|value| !(0x10000..0x7fff_0000_0000).contains(value))
        {
            return Err("Capture identity pointer is invalid".into());
        }
        let result = (|| -> Result<bool, ProcessError> {
            Ok(read_value::<usize>(reader, self.base + offsets::fake_data_model::pointer())? == self.fake
                && read_value::<usize>(reader, self.fake + offsets::fake_data_model::real_data_model())? == self.model
                && read_value::<u64>(reader, self.model + offsets::data_model::place_id())? == self.place_id
                && read_value::<usize>(reader, self.players + offsets::player::local_player())? == self.player
                && read_value::<u64>(reader, self.player + offsets::player::user_id())? == self.user_id
                && Instance::new(reader, self.players).parent()?.map(|value| value.address) == Some(self.model)
                && Instance::new(reader, self.player).parent()?.map(|value| value.address) == Some(self.players)
                && Instance::new(reader, self.network).parent()?.map(|value| value.address) == Some(self.model)
                && Instance::new(reader, self.replicator).parent()?.map(|value| value.address) == Some(self.network))
        })();
        match result {

            Ok(true) => Ok(()),
            _ => Err("Capture account or object ownership changed".into()),

        }

    }
}

fn discover(reader: &Reader, base: usize, input: &Input) -> Result<Option<Pin>, String> {

    let result = (|| -> Result<Option<Pin>, ProcessError> {

        if read_value::<u16>(reader, base)? != 0x5a4d {
            return Err(ProcessError::Identity("Capture module header changed".into()));
        }
        let fake: usize = read_value(reader, base + offsets::fake_data_model::pointer())?;
        if fake < 0x10000 { return Ok(None); }
        if fake >= 0x7fff_0000_0000 { return Err(ProcessError::InvalidString); }
        let model: usize = read_value(reader, fake + offsets::fake_data_model::real_data_model())?;
        if model < 0x10000 { return Ok(None); }
        if model >= 0x7fff_0000_0000 { return Err(ProcessError::InvalidString); }
        let place: u64 = read_value(reader, model + offsets::data_model::place_id())?;
        if place == 0 { return Ok(None); }
        if place != input.place_id {
            return Err(ProcessError::Identity("Capture experience changed".into()));
        }
        let children = Instance::new(reader, model).children_complete(256)
            .map_err(|error| ProcessError::Identity(error.to_string()))?;
        let (mut players, mut network) = (0, 0);
        for child in children {
            match child.class()?.as_str() {

                "Players" => {

                    if players != 0 { return Err(ProcessError::Identity("Duplicate Players services".into())); }
                    players = child.address;

                }
                "NetworkClient" => {

                    if network != 0 { return Err(ProcessError::Identity("Duplicate NetworkClient services".into())); }
                    network = child.address;

                }
                _ => {},

            }
        }
        if players == 0 || network == 0 { return Ok(None); }
        let player: usize = read_value(reader, players + offsets::player::local_player())?;
        if player < 0x10000 { return Ok(None); }
        if player >= 0x7fff_0000_0000 { return Err(ProcessError::InvalidString); }
        let user_id: u64 = read_value(reader, player + offsets::player::user_id())?;
        if user_id == 0 { return Ok(None); }
        if user_id != input.user_id {
            return Err(ProcessError::Identity("Capture account changed".into()));
        }
        let replicas = Instance::new(reader, network).children_complete(8)
            .map_err(|error| ProcessError::Identity(error.to_string()))?;
        let mut replicator = 0;
        for child in replicas {
            if child.class()? == "ClientReplicator" {

                if replicator != 0 { return Err(ProcessError::Identity("Duplicate client replicators".into())); }
                replicator = child.address;

            }
        }
        if replicator == 0 { return Ok(None); }
        Ok(Some(Pin { base, fake, model, players, player, network, replicator, user_id, place_id: place }))

    })();
    result.map_err(|error| error.to_string())

}

struct Owner {
    started: Instant,
    child: Option<std::process::Child>,
    reader: Option<Reader>,
    module_base: usize,
    pin: Option<Pin>,
}

impl Owner {
    fn check(&mut self) -> Result<(), String> {

        if self.started.elapsed() >= Duration::from_secs(700) {
            return Err("Capture lifetime exceeded".into());
        }
        if let Some(child) = &mut self.child {
            if child.try_wait().map_err(|_| "Capture child status unavailable")?.is_some() {
                return Err("Owned capture Player exited".into());
            }
        } else if self.started.elapsed() >= Duration::from_secs(60) {
            return Err("Capture launch was not released".into());
        }
        if let (Some(reader), Some(pin)) = (&self.reader, self.pin) {
            pin.check(reader)?;
        }
        Ok(())

    }
}

fn save(directory: &Path, name: &str, value: &impl Serialize) -> Result<(), String> {

    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "Capture receipt encoding failed")?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(directory.join(name))
        .map_err(|_| "Capture receipt already exists or is unavailable")?;
    file.write_all(&bytes).map_err(|_| "Capture receipt write failed")?;
    file.sync_all().map_err(|_| "Capture receipt flush failed".to_string())

}

#[test]
#[ignore = "reviewed native original capture; requires owned config, cold launch release and read-only target identity"]
fn native_original_capture() {

    let directory = PathBuf::from(std::env::var_os("A7MC_ASSET_CAPTURE_DIR").expect("Capture directory is required"));
    assert!(directory.is_absolute() && !directory.join("result.json").exists());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    assert_eq!(input.user_id, 8577118279);
    assert_eq!(input.place_id, 13772394625);
    assert_eq!(input.player_sha256, "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe");
    assert_eq!(input.ca_sha256, "12026f3c030158e7ae1e48faaeac538857bac23a9e4ec36dd019856a510c3538");
    assert_eq!(input.asset_ids, vec![936447863, 5989945551, 9533204568, 12942158384, 14916920570, 14917060869]);
    let _offsets = OffsetScope::select(&input.player_sha256).expect("Capture layout must match its pinned binary");
    let owner = Arc::new(Mutex::new(Owner {
        started: Instant::now(),
        child: None,
        reader: None,
        module_base: 0,
        pin: None,
    }));
    let guard_owner = owner.clone();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    runtime.block_on(async {

        let proxy = AssetProxy::start_capture(
            input.user_id,
            input.asset_ids.clone(),
            Arc::new(move || {
                guard_owner.lock().map_err(|_| "Capture owner unavailable")?.check()
            }),
        )
        .await
        .unwrap();
        let mut trust = proxy.prepare_client(&input.player, &input.player_sha256).unwrap();
        assert_eq!(trust.state().original_sha256, input.ca_sha256);
        let recovery = directory.join("recovery");
        fs::create_dir(&recovery).unwrap();
        let snapshot = trust.snapshot(&recovery).unwrap();
        save(&directory, "prepared.json", &snapshot).unwrap();
        let result: Result<(), String> = async {

            let deadline = Instant::now() + Duration::from_secs(50);
            while !directory.join("launch").exists() {

                if Instant::now() >= deadline {
                    return Err("Capture launch was not released".into());
                }
                tokio::time::sleep(Duration::from_millis(100)).await;

            }
            trust.apply()?;
            let child = proxy.launch_client(&trust, Some(input.place_id))?;
            let pid = child.id();
            owner.lock().map_err(|_| "Capture owner unavailable")?.child = Some(child);
            save(&directory, "launched.json", &json!({"pid":pid, "replacement_routes":0}))?;
            let deadline = Instant::now() + Duration::from_secs(500);
            let mut next_discovery = Instant::now();
            loop {

                if !proxy.state()?.active || directory.join("stop").exists() || Instant::now() >= deadline {
                    break;
                }
                if owner.lock().map_err(|_| "Capture owner unavailable")?.reader.is_none()
                    && directory.join("target.json").exists()
                {

                    let target: Target = serde_json::from_slice(
                        &fs::read(directory.join("target.json")).map_err(|_| "Capture target receipt unavailable")?,
                    )
                    .map_err(|_| "Capture target receipt invalid")?;
                    if target.pid != pid
                        || target.creation == 0
                        || !(0x10000..0x7fff_0000_0000).contains(&target.module_base)
                    {
                        return Err("Capture target does not match its launched child".into());
                    }
                    // safety: only a query/read handle is requested and successful ownership is transferred once.
                    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) }
                        .map_err(|_| "Capture reader unavailable")?;
                    let reader = Reader {
                        handle: unsafe { OwnedHandle::from_raw_handle(handle.0) },
                        creation: target.creation,
                        reads: AtomicUsize::new(0),
                        bytes: AtomicUsize::new(0),
                    };
                    reader.check()?;
                    let mut current = owner.lock().map_err(|_| "Capture owner unavailable")?;
                    current.reader = Some(reader);
                    current.module_base = target.module_base;

                }
                if !directory.join("pinned.json").exists() && Instant::now() >= next_discovery {

                    next_discovery = Instant::now() + Duration::from_millis(500);
                    let mut current = owner.lock().map_err(|_| "Capture owner unavailable")?;
                    if let Some(reader) = &current.reader {
                        if let Some(pin) = discover(reader, current.module_base, &input)? {

                            pin.check(reader)?;
                            save(&directory, "pinned.json", &pin)?;
                            current.pin = Some(pin);

                        }
                    }

                }
                let pinned = owner.lock().map_err(|_| "Capture owner unavailable")?.pin.is_some();
                if pinned {

                    let assets = proxy.captured()?;
                    let count = assets.len();
                    let report = assets
                        .iter()
                        .map(|asset| json!({
                        "asset_id":asset.asset_id, "sha256":asset.sha256,
                        "bytes":asset.bytes.len(), "requests":asset.requests,
                    }))
                        .collect::<Vec<_>>();
                    fs::write(
                        directory.join("progress.json"),
                        serde_json::to_vec_pretty(&report).map_err(|_| "Capture progress encoding failed")?,
                    )
                    .map_err(|_| "Capture progress write failed")?;
                    if count == input.asset_ids.len() {
                        break;
                    }

                }
                tokio::time::sleep(Duration::from_millis(100)).await;

            }
            if owner.lock().map_err(|_| "Capture owner unavailable")?.pin.is_none() {
                return Err("Capture account and session identity were not verified".into());
            }
            let assets = proxy.captured()?;
            for asset in &assets {

                let name = format!("{}_{}.bin", asset.asset_id, asset.sha256);
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(directory.join(name))
                    .map_err(|_| "Original capture output unavailable")?;
                file.write_all(&asset.bytes).map_err(|_| "Original capture write failed")?;
                file.sync_all().map_err(|_| "Original capture flush failed")?;

            }
            if assets.len() != input.asset_ids.len() {
                return Err("Original capture coverage is incomplete".into());
            }
            Ok(())

        }
        .await;
        let finished = save(
            &directory,
            "capture_finished.json",
            &json!({
            "capture":result, "normal_close_required":true, "active_session_verified":false,
        }),
        );
        let closed: Result<(), String> = async {

            let deadline = Instant::now() + Duration::from_secs(120);
            loop {

                let exited = {

                    let mut current = owner.lock().map_err(|_| "Capture owner unavailable")?;
                    match &mut current.child {

                        None => true,
                        Some(child) => child.try_wait().map_err(|_| "Capture child status unavailable")?.is_some(),

                    }

                };
                if exited {
                    return Ok(());
                }
                if Instant::now() >= deadline {
                    return Err("Owned Player is still running; recovery snapshot was preserved".into());
                }
                tokio::time::sleep(Duration::from_millis(100)).await;

            }

        }
        .await;
        let stopped = proxy.stop().await;
        let restored = if closed.is_ok() {
            trust.restore()
        } else {
            Err("Player CA recovery requires normal client exit; snapshot was preserved".to_string())
        };
        let counters = owner.lock().unwrap().reader.as_ref().map(|reader| json!({
            "reads":reader.reads.load(Ordering::Relaxed), "bytes":reader.bytes.load(Ordering::Relaxed),
        }));
        save(
            &directory,
            "result.json",
            &json!({
            "capture":result, "finished":finished, "closed":closed, "stop":stopped, "restore":restored,
            "identity_reads":counters,
            "active_session_verified":false, "recovery_required":restored.is_err(),
            "process_writes":0, "engine_calls":0, "script_execution":0, "replacement_routes":0,
            "native_render_verified":false, "full_skin_verified":false,
        }),
        )
        .unwrap();
        result.unwrap();
        finished.unwrap();
        closed.unwrap();
        stopped.unwrap();
        restored.unwrap();

    });

}

struct Memory {
    values: BTreeMap<usize, u64>,
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if buffer.len() != 8 {
            return Err(ProcessError::InvalidString);
        }
        buffer.copy_from_slice(&self.values.get(&address).ok_or(ProcessError::InvalidString)?.to_le_bytes());
        Ok(())

    }
}

#[test]
fn capture_pin_rejects_replaced_roots_accounts_and_detached_connections() {

    let pin = Pin {
        base: 0x100000,
        fake: 0x110000,
        model: 0x120000,
        players: 0x130000,
        player: 0x140000,
        network: 0x150000,
        replicator: 0x160000,
        user_id: 8577118279,
        place_id: 13772394625,
    };
    let fields = [
        (pin.base + offsets::fake_data_model::pointer(), pin.fake as u64),
        (pin.fake + offsets::fake_data_model::real_data_model(), pin.model as u64),
        (pin.model + offsets::data_model::place_id(), pin.place_id),
        (pin.players + offsets::player::local_player(), pin.player as u64),
        (pin.player + offsets::player::user_id(), pin.user_id),
        (pin.players + offsets::instance::parent(), pin.model as u64),
        (pin.player + offsets::instance::parent(), pin.players as u64),
        (pin.network + offsets::instance::parent(), pin.model as u64),
        (pin.replicator + offsets::instance::parent(), pin.network as u64),
    ];
    let mut memory = Memory { values: fields.into_iter().collect() };
    assert!(pin.check(&memory).is_ok());
    let invalid = Pin { base: usize::MAX, ..pin };
    assert!(invalid.check(&memory).is_err());
    for (address, original) in fields {

        memory.values.insert(address, original + 1);
        assert!(pin.check(&memory).is_err(), "changed fence at {address:x}");
        memory.values.insert(address, original);
        assert!(pin.check(&memory).is_ok());

    }
    memory.values.remove(&(pin.replicator + offsets::instance::parent()));
    assert!(pin.check(&memory).is_err());

}
