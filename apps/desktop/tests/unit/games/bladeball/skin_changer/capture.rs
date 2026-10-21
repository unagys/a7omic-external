use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{FILETIME, HANDLE, STILL_ACTIVE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
};

use crate::offsets;
use crate::process::{ProcessError, ProcessIo, read_value};
use crate::sdk::Instance;
use crate::services::luau_decompiler;

#[path = "state.rs"]
mod state;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    pid: u32,
    creation: u64,
    player: PathBuf,
    module_base: usize,
    module_size: usize,
    user_id: u64,
    place_id: u64,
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
        let (mut creation, mut exit, mut kernel, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let mut code = 0;
        // safety: the query handle is owned and outputs reference initialized local storage.
        unsafe {

            GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
                .map_err(|error| error.to_string())?;
            GetExitCodeProcess(handle, &mut code).map_err(|error| error.to_string())?;

        }
        let birth = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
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
            || buffer.len() > 1024 * 1024
            || address.checked_add(buffer.len()).is_none_or(|end| end >= 0x8000_0000_0000)
            || self.reads.fetch_add(1, Ordering::Relaxed) >= 8192
            || self.bytes.fetch_add(buffer.len(), Ordering::Relaxed) + buffer.len() > 8 * 1024 * 1024
        {
            return Err(ProcessError::Identity("Script capture read budget exceeded".into()));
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

fn child<'a>(parent: Instance<'a>, children: &[Instance<'a>], name: &str) -> Instance<'a> {

    let matches = children.iter().filter(|child| child.name().unwrap().trim_end() == name).collect::<Vec<_>>();
    assert_eq!(matches.len(), 1, "Expected one child named {name}");
    let child = *matches[0];
    assert_eq!(child.parent().unwrap().unwrap().address, parent.address);
    child

}

fn save(directory: &std::path::Path, name: &str, bytes: &[u8]) {

    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(directory.join(name))
        .unwrap()
        .write_all(bytes)
        .unwrap();

}

#[test]
#[ignore = "pinned read-only development script capture; disconnected client evidence, no execution"]
fn capture_sword_effect_bytecode() {

    let directory = PathBuf::from(std::env::var_os("A7MC_SWORD_SOURCE_DIR").expect("Capture directory is required"));
    assert!(directory.is_absolute());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    assert_eq!(input.place_id, 13772394625);
    assert_eq!(input.user_id, 8577118279);
    assert_eq!(offsets::active_version(), "version-cec3ad5889b447cf");
    let executable_sha = format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap()));
    assert_eq!(executable_sha, "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe");
    let table = fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("offsets/__offsets.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&table)),
               "e5a9cba70e730aeb358c642f98cb7903a9651801d7290a8b4831c0c6e915e719");
    // safety: ownership of the new query/read handle transfers exactly once to OwnedHandle.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, input.pid).unwrap() };
    let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    assert_eq!(crate::process::process_path(HANDLE(handle.as_raw_handle())).unwrap(), input.player.to_str().unwrap());
    let reader = Reader {
        handle,
        creation: input.creation,
        reads: AtomicUsize::new(0),
        bytes: AtomicUsize::new(0),
    };
    let mut header = [0; 4096];
    reader.read_bytes(input.module_base, &mut header).unwrap();
    assert_eq!(&header[..2], b"MZ");
    let nt = u32::from_le_bytes(header[60..64].try_into().unwrap()) as usize;
    assert_eq!(&header[nt..nt + 4], b"PE\0\0");
    assert_eq!(u16::from_le_bytes(header[nt + 4..nt + 6].try_into().unwrap()), 0x8664);
    assert_eq!(u32::from_le_bytes(header[nt + 80..nt + 84].try_into().unwrap()) as usize, input.module_size);
    let fake: usize = read_value(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap();
    let model: usize = read_value(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap();
    let root = Instance::new(&reader, model);
    assert_eq!(root.class().unwrap(), "DataModel");
    assert_eq!(read_value::<u64>(&reader, model + offsets::data_model::place_id()).unwrap(), input.place_id);
    let services = root.children_complete(256).unwrap();
    let players = child(root, &services, "Players");
    let player: usize = read_value(&reader, players.address + offsets::player::local_player()).unwrap();
    assert_eq!(read_value::<u64>(&reader, player + offsets::player::user_id()).unwrap(), input.user_id);
    let storage = child(root, &services, "ReplicatedStorage");
    let stored = storage.children_complete(256).unwrap();
    let controllers = child(storage, &stored, "Controllers");
    let shared = child(storage, &stored, "Shared");
    let controlled = controllers.children_complete(128).unwrap();
    let shared_children = shared.children_complete(256).unwrap();
    let swords = child(controllers, &controlled, "SwordsController");
    let sword_children = swords.children_complete(64).unwrap();
    let targets = [
        swords,
        child(swords, &sword_children, "PRY"),
        child(controllers, &controlled, "VFXController"),
        child(shared, &shared_children, "SwordAPI"),
    ];
    let mut records = Vec::new();
    for (index, target) in targets.into_iter().enumerate() {

        reader.check().unwrap();
        let script = luau_decompiler::require_script(&reader, model, target.address).unwrap();
        let mut record = json!({"script":script.dto(),"executed":false});
        let marker = match script.name.trim_end() {

            "SwordsController" => Some("OnParrySuccess"),
            "VFXController" => Some("VFXExplode"),
            _ => None,

        };
        let mut candidates = luau_decompiler::probe(&reader, &script, marker);
        let bytecode = if candidates.len() == 1 {

            let (offset, bytecode) = candidates.pop().unwrap();
            record["candidate_offset"] = offset.into();
            Ok(bytecode)

        } else {

            record["candidate_count"] = candidates.len().into();
            Err("No unique checksum-validated bytecode field".to_string())

        };
        match bytecode {

            Ok(bytecode) => {

                let filename = format!("bytecode_{index}.bin");
                record["sha256"] = format!("{:x}", Sha256::digest(&bytecode.bytes)).into();
                record["bytecode_bytes"] = bytecode.bytes.len().into();
                record["compressed_bytes"] = bytecode.compressed_bytes.into();
                save(&directory, &filename, &bytecode.bytes);
                match luau_decompiler::decompile(bytecode.bytes.clone(), Duration::from_secs(20)) {

                    Ok(source) if source.len() <= 256 * 1024 => {

                        let filename = format!("source_{index}.luau");
                        save(&directory, &filename, source.as_bytes());
                        record["source_file"] = filename.into();

                    }
                    Ok(_) => record["source_error"] = "Source exceeded capture bound".into(),
                    Err(error) => {

                        record["source_error"] = error.into();
                        // retain a diagnostic draft without weakening the worker's compile gate.
                        if let Ok(draft) = a7omic_luau_decompiler::decompile(&bytecode.bytes)
                            && draft.len() <= 1024 * 1024
                        {

                            let filename = format!("source_{index}.unverified.luau");
                            save(&directory, &filename, draft.as_bytes());
                            record["unverified_source_file"] = filename.into();

                        }

                    }

                }

            }
            Err(error) => record["bytecode_error"] = error.into(),

        }
        reader.check().unwrap();
        assert_eq!(luau_decompiler::require_script(&reader, model, target.address).unwrap().path, script.path);
        records.push(record);

    }
    assert_eq!(read_value::<usize>(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap(), model);
    assert_eq!(read_value::<usize>(&reader, players.address + offsets::player::local_player()).unwrap(), player);
    reader.check().unwrap();
    let report = json!({"pid":input.pid,"creation":input.creation,"data_model":model,"player":player,
        "client_state":"disconnected","query_read_only":true,"process_writes":0,"engine_calls":0,
        "reads":reader.reads.load(Ordering::Relaxed),"bytes":reader.bytes.load(Ordering::Relaxed),"records":records});
    save(&directory, "report.json", &serde_json::to_vec_pretty(&report).unwrap());
    let records = report["records"].as_array().unwrap();
    let candidate_offsets = records
        .iter()
        .filter_map(|record| record["candidate_offset"].as_u64())
        .collect::<std::collections::BTreeSet<_>>();
    assert!(records.iter().all(|record| record.get("bytecode_error").is_none()), "Bytecode unavailable; see report.json");
    assert_eq!(candidate_offsets.len(), 1, "Module bytecode layouts disagreed");
    assert!(records.iter().all(|record| record.get("source_error").is_none()), "Decompilation incomplete; see report.json");

}

#[test]
#[ignore = "requires the immutable, user-authorized Potassium source and dependency capture"]
fn captured_sdk_sources_compile_without_execution() {

    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let directory = repository.join("work/bladeball_sword_effects_20261012/evidence/effects_20261013_attached_a");
    let sources = [
        ("source_1.luau", "384c1089fcd295ba07b6a183067bb6f678721427eb70f77f1aa5822dc3d6bac3"),
        ("source_2.luau", "4def6731f760dd41a6d21b96a699dc8bafa0d2e0b33419f4bedc7a6d27b1d757"),
        ("source_3.luau", "7e315f6150fde67e58942e231c53d9066261c3d55814cfbe43f8086a81992a94"),
        ("source_4.luau", "da5cc7977a9c0ca8bdf3d35d46c4f2ec0176b234415aeb901a749a1c8402fbd5"),
        ("fx_source_1.luau", "205a9136569cb0d03849393af65bdb3c8ed7584b13c3ae88b5441d9d98ab5ae2"),
    ];
    for (filename, hash) in sources {

        let source = fs::read(directory.join(filename)).unwrap();
        assert!(!source.is_empty() && source.len() <= 4 * 1024 * 1024);
        assert_eq!(format!("{:x}", Sha256::digest(&source)), hash, "{filename}");
        mlua::chunk::Compiler::new().compile(&source).unwrap_or_else(|error| panic!("{filename}: {error}"));

    }
    let bytes = fs::read(directory.join("dependency_report.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&bytes)),
               "72f16be8630e515d7d2ffc841bb9d0e9e173dc98ef7dceac3146e3bd08dac331");
    let report: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report["replicas_already_loaded"], true);
    let collections = report["collection_cache"].as_array().unwrap();
    assert_eq!(collections[0]["metadata"]["SlashName"], "PrinceSlash");
    assert_eq!(collections[0]["metadata"]["AnimationType"], "Prince");
    assert_eq!(collections[1]["metadata"]["__Serialized"], true);
    assert!(collections.iter().all(|collection| collection["instances"].as_array().unwrap().is_empty()));
    let animations = report["animations"].as_array().unwrap();
    for (name, r6, r15) in [
        ("Idle", "rbxassetid://14909670696", "rbxassetid://126594516560748"),
        ("GrabParry", "rbxassetid://14909890816", "rbxassetid://135642132612491"),
        ("SuccessParry", "rbxassetid://14910040681", "rbxassetid://128491840503048"),
    ] {

        let animation = animations.iter().find(|animation| animation["name"] == name).unwrap();
        assert_eq!(animation["asset_id"], r6);
        assert_eq!(animation["attributes"]["R15Id"], r15);
        assert_eq!(animation["attributes"][name], true);

    }

}

#[test]
#[ignore = "requires the immutable ClientFX prototype source and PrinceSlash graph capture"]
fn captured_client_fx_matches_prince_slash_paths_without_execution() {

    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let directory = repository.join("work/bladeball_sword_effects_20261012/evidence/prince_client_fx_88712_20261013_b");
    let source = fs::read(directory.join("client_fx.luau")).unwrap();
    assert_eq!(source.len(), 239_434);
    assert_eq!(format!("{:x}", Sha256::digest(&source)),
               "85efa8de2feca7d010c3bd5c21412e8a1177bd597ff0dbd9b12e6e2ae3467e09");
    mlua::chunk::Compiler::new().compile(&source).unwrap();
    let bytecode = fs::read(directory.join("client_fx.bytecode")).unwrap();
    assert_eq!(bytecode.len(), 189_264);
    assert_eq!(format!("{:x}", Sha256::digest(&bytecode)),
               "62f8224abebf954f4e9118bd280953fbf5b201e3362298bf9e1b9a33c4bb630e");
    let receipt = fs::read(directory.join("client_fx_report.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&receipt)),
               "c68257d5dfda0410a19285ddd0a5e18953a2edc49f67a23a4a02ebcc126c6d41");
    let receipt: serde_json::Value = serde_json::from_slice(&receipt).unwrap();
    assert_eq!(receipt["source_path"], "StarterPlayer.StarterPlayerScripts.EffectScripts.ClientFX");
    assert_eq!(receipt["source_class"], "LocalScript");
    assert_eq!(receipt["pid"], 88712);
    assert_eq!(receipt["user_id"], 8577118279u64);
    assert_eq!(receipt["active_session_verified"], false);
    assert_eq!(receipt["physical_mounts"], 0);
    assert_eq!(receipt["effect_activations"], 0);

    let source = std::str::from_utf8(&source).unwrap();
    assert!(source.contains("ParrySuccessAll.OnClientEvent:Connect(parrySuccessAll)"));
    assert!(source.contains("ParrySuccessClient.Event:Connect(parrySuccessAll)"));
    let begin = source.find("if u114 == \"Prince Blade\" or u114 == \"Emperor Blade\" then").unwrap();
    let branch = source[begin..].split("return;").next().unwrap();
    assert!(branch.contains("v121.Orientation = Vector3.new(u113.Orientation.X, u113.Orientation.Y, 45)"));
    assert!(branch.contains("v121.glitch:Play()"));
    assert!(!branch.contains("task.wait") && !branch.contains("task.delay"));
    let graph = fs::read(
        repository.join("work/bladeball_sword_effects_20261012/evidence/prince_slash_88712_20261013_a/oracle.json"),
    )
    .unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&graph)),
               "13c12bcef34ef424e99772d33d72ebc1b04ca5ff747e6aaa4e4c728482aacd65");
    let graph: serde_json::Value = serde_json::from_slice(&graph).unwrap();
    let nodes = graph["nodes"].as_array().unwrap();
    for (path, count) in [
        ("Attachment.RealLa", 1),
        ("Attachment.Specs1", 5),
        ("Attachment.Specs2", 5),
        ("att2.Specs2", 5),
        ("att2.chb", 1),
    ] {

        assert!(branch.contains(&format!("v121.{path}:Emit(u29 * {count})")));
        let (attachment, name) = path.split_once('.').unwrap();
        let parent = nodes
            .iter()
            .find(|node| {
                node["class"] == "Attachment"
                    && node["properties"]["Name"].as_str().unwrap_or("Attachment") == attachment
            })
            .unwrap();
        assert!(parent["id"].is_string());
        let node = nodes
            .iter()
            .find(|node| {
                node["parent"] == parent["id"] && node["properties"]["Name"].as_str() == Some(name)
            })
            .unwrap();
        assert_eq!(node["class"], "ParticleEmitter");
        assert_eq!(node["properties"]["Enabled"], false);
        assert_eq!(node["attributes"]["EmitCount"], count);

    }

}

struct OffsetScope(usize);

#[test]
#[ignore = "immutable live callback bytecode capture; source validation only, never execution"]
fn capture_live_callback_decompile() {

    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let directory = repository.join("work/bladeball_sword_effects_20261012/evidence/prince_live_107052_20261013_a");
    assert!(!directory.join("rust_decompile.json").exists());
    let bytes = fs::read(directory.join("callback_1.bytecode")).unwrap();
    assert_eq!(bytes.len(), 189_256);
    assert_eq!(format!("{:x}", Sha256::digest(&bytes)),
               "c2d3964a671a51b6c67575940cf3faa5e5545e51e35f8800a6642286e634212f");
    let receipt = fs::read(directory.join("report.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&receipt)),
               "c97f132c252ba044090c2f963b469e8582172cb5011cce9f5f58adca7a68a962");
    let receipt: serde_json::Value = serde_json::from_slice(&receipt).unwrap();
    assert_eq!(receipt["pid"], 107052);
    assert_eq!(receipt["user_id"], 8577118279u64);
    assert_eq!(receipt["place_id"], 13772394625u64);
    assert_eq!(receipt["job_id"], "2ee61d3b-0df8-4216-af8e-ad1bc1ddf333");
    assert_eq!(receipt["mounts"], 0);
    assert_eq!(receipt["effect_activations"], 0);
    assert_eq!(receipt["fetch_calls"], 0);
    let callbacks = receipt["callbacks"].as_array().unwrap();
    assert_eq!(callbacks.len(), 2);
    for (event, class) in [("ParrySuccessAll", "RemoteEvent"), ("ParrySuccessClient", "BindableEvent")] {

        let callback = callbacks.iter().find(|callback| callback["event"] == event).unwrap();
        assert_eq!(callback["class"], class);
        assert_eq!(callback["owner"], "Players.lil_brxyan.PlayerScripts.EffectScripts.ClientFX");
        assert_eq!(callback["owner_class"], "LocalScript");
        assert_eq!(callback["callback_type"], "function");

    }

    let mut report = json!({"pid":107052,"bytecode_bytes":bytes.len(),"source_accepted":false,
        "source_executed":false,"effect_activations":0,"native_render_verified":false});
    match luau_decompiler::decompile(bytes, Duration::from_secs(30)) {

        Ok(source) => {

            assert!(source.len() <= 1024 * 1024);
            mlua::chunk::Compiler::new().compile(&source).unwrap();
            report["source_accepted"] = true.into();
            report["source_bytes"] = source.len().into();
            report["source_sha256"] = format!("{:x}", Sha256::digest(source.as_bytes())).into();
            save(&directory, "callback_1.rust.luau", source.as_bytes());

        }
        Err(error) => report["source_error"] = error.into(),

    }
    save(&directory, "rust_decompile.json", &serde_json::to_vec_pretty(&report).unwrap());
    println!("{report}");

}

fn capture_version(hash: &str) -> Option<&'static str> {

    match hash {

        "079449981533a8a369345256b6b3f28c570f1da31a42cd066135529f952273a2" => {
            Some("version-02c37bc51a384b8f")
        }
        "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe" => {
            Some("version-cec3ad5889b447cf")
        }
        _ => None,

    }

}

#[test]
fn cached_capture_rejects_unknown_builds() {

    for (hash, version) in [
        ("079449981533a8a369345256b6b3f28c570f1da31a42cd066135529f952273a2", "version-02c37bc51a384b8f"),
        ("11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe", "version-cec3ad5889b447cf"),
    ] {

        assert_eq!(capture_version(hash), Some(version));
        assert_eq!(offsets::version_for_binary_sha256(hash), Some(version));

    }
    assert_eq!(capture_version(&"0".repeat(64)), None);
    assert_eq!(capture_version("version-cec3ad5889b447cf"), None);

}

impl Drop for OffsetScope {
    fn drop(&mut self) {

        offsets::activate_version(self.0);

    }
}

fn capture_hierarchy(
    node: Instance<'_>,
    parent: usize,
    path: String,
    depth: usize,
    records: &mut Vec<serde_json::Value>,
) {

    assert!(depth <= 4 && records.len() < 32, "PrinceSlash hierarchy bound exceeded");
    let name = node.name().unwrap();
    let class = node.class().unwrap();
    assert_eq!(node.parent().unwrap().map(|value| value.address), Some(parent));
    let children = node.children_complete(16).unwrap();
    records.push(json!({"address":node.address,"parent":parent,"name":name,"class":class,"path":path}));
    for child in children {

        let child_name = child.name().unwrap();
        capture_hierarchy(child, node.address, format!("{path}/{child_name}"), depth + 1, records);

    }
    assert_eq!(node.parent().unwrap().map(|value| value.address), Some(parent));
    assert_eq!(node.name().unwrap(), name);
    assert_eq!(node.class().unwrap(), class);

}

#[test]
#[ignore = "query-only current-build PrinceSlash hierarchy; no raw property layouts or effect execution"]
fn capture_cached_prince_slash_hierarchy() {

    capture_cache(true);

}

#[test]
#[ignore = "query-only current-build sword ingress and decoded cache; no fetch, mount, or effect execution"]
fn capture_cached_sword_inputs() {

    capture_cache(false);

}

fn capture_cache(capture_slash: bool) {

    let directory = PathBuf::from(std::env::var_os("A7MC_SWORD_CACHE_DIR").expect("Capture directory is required"));
    assert!(directory.is_absolute() && !directory.join("hierarchy.json").exists()
        && !directory.join("inputs.json").exists());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    assert_eq!(input.place_id, 13772394625);
    assert_eq!(input.user_id, 8577118279);
    let hash = format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap()));
    let version = capture_version(&hash).expect("Capture binary has not been reviewed");
    assert_eq!(offsets::version_for_binary_sha256(&hash), Some(version));
    let _offsets = OffsetScope(offsets::active_index());
    offsets::activate_version(offsets::version_index(version).unwrap());
    // safety: ownership of the new query/read handle transfers exactly once to OwnedHandle.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, input.pid).unwrap() };
    let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    assert_eq!(crate::process::process_path(HANDLE(handle.as_raw_handle())).unwrap(), input.player.to_str().unwrap());
    let reader = Reader {
        handle,
        creation: input.creation,
        reads: AtomicUsize::new(0),
        bytes: AtomicUsize::new(0),
    };
    reader.check().unwrap();
    let mut header = [0; 4096];
    reader.read_bytes(input.module_base, &mut header).unwrap();
    assert_eq!(&header[..2], b"MZ");
    let nt = u32::from_le_bytes(header[60..64].try_into().unwrap()) as usize;
    assert!(nt < header.len() - 84);
    assert_eq!(&header[nt..nt + 4], b"PE\0\0");
    assert_eq!(u16::from_le_bytes(header[nt + 4..nt + 6].try_into().unwrap()), 0x8664);
    assert_eq!(u32::from_le_bytes(header[nt + 80..nt + 84].try_into().unwrap()) as usize, input.module_size);
    let fake: usize = read_value(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap();
    let model: usize = read_value(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap();
    let root = Instance::new(&reader, model);
    assert_eq!(root.class().unwrap(), "DataModel");
    assert_eq!(read_value::<u64>(&reader, model + offsets::data_model::place_id()).unwrap(), input.place_id);
    let services = root.children_complete(256).unwrap();
    let players = child(root, &services, "Players");
    let player: usize = read_value(&reader, players.address + offsets::player::local_player()).unwrap();
    assert_eq!(read_value::<u64>(&reader, player + offsets::player::user_id()).unwrap(), input.user_id);
    let storage = child(root, &services, "ReplicatedStorage");
    let stored = storage.children_complete(256).unwrap();
    let cache = child(storage, &stored, "DeserializedInstances");
    let cached = cache.children_complete(128).unwrap();
    let cached_roots = cached
        .iter()
        .map(|node| {

            assert_eq!(node.parent().unwrap().map(|value| value.address), Some(cache.address));
            json!({"address":node.address,"name":node.name().unwrap(),"class":node.class().unwrap()})

        })
        .collect::<Vec<_>>();
    let local = Instance::new(&reader, player);
    assert_eq!(local.parent().unwrap().map(|value| value.address), Some(players.address));
    let local_children = local.children_complete(64).unwrap();
    let gui = child(local, &local_children, "PlayerGui");
    let (gui_children, ingress_error) = match gui.children_complete(384) {

        Ok(children) => (children, None),
        Err(error) => (Vec::new(), Some(error.to_string())),

    };
    let ingress = gui_children
        .iter()
        .filter(|node| node.name().unwrap() == "ReplicatedInstances")
        .copied()
        .collect::<Vec<_>>();
    assert!(ingress.len() <= 1, "Duplicate serialized ingress owner");
    let mut transient = Vec::new();
    for owner in &ingress {

        assert_eq!(owner.parent().unwrap().map(|value| value.address), Some(gui.address));
        for collection in owner.children_complete(16).unwrap() {

            assert_eq!(collection.parent().unwrap().map(|value| value.address), Some(owner.address));
            let name = collection.name().unwrap();
            if !["Swords", "SwordFX"].contains(&name.as_str()) {
                continue;
            }
            for node in collection.children_complete(64).unwrap() {

                assert_eq!(node.parent().unwrap().map(|value| value.address), Some(collection.address));
                transient.push(json!({"address":node.address,"parent":collection.address,"collection":name,
                    "name":node.name().unwrap(),"class":node.class().unwrap()}));

            }

        }

    }
    assert_eq!(read_value::<usize>(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap(), fake);
    assert_eq!(read_value::<usize>(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap(), model);
    assert_eq!(read_value::<usize>(&reader, players.address + offsets::player::local_player()).unwrap(), player);
    assert_eq!(read_value::<u64>(&reader, player + offsets::player::user_id()).unwrap(), input.user_id);
    assert_eq!(read_value::<u64>(&reader, model + offsets::data_model::place_id()).unwrap(), input.place_id);
    assert_eq!(storage.parent().unwrap().map(|value| value.address), Some(model));
    assert_eq!(cache.parent().unwrap().map(|value| value.address), Some(storage.address));
    assert_eq!(local.parent().unwrap().map(|value| value.address), Some(players.address));
    assert_eq!(gui.parent().unwrap().map(|value| value.address), Some(player));
    for owner in &ingress {

        assert_eq!(owner.parent().unwrap().map(|value| value.address), Some(gui.address));
        assert_eq!(owner.name().unwrap(), "ReplicatedInstances");

    }
    for row in &cached_roots {

        let node = Instance::new(&reader, row["address"].as_u64().unwrap() as usize);
        assert_eq!(node.parent().unwrap().map(|value| value.address), Some(cache.address));
        assert_eq!(node.name().unwrap(), row["name"].as_str().unwrap());
        assert_eq!(node.class().unwrap(), row["class"].as_str().unwrap());

    }
    reader.check().unwrap();
    let report = json!({
        "pid":input.pid,"creation":input.creation,"binary_sha256":hash,"offset_version":version,
        "user_id":input.user_id,"place_id":input.place_id,"data_model":model,"cache":cache.address,
        "reads":reader.reads.load(Ordering::Relaxed),"bytes":reader.bytes.load(Ordering::Relaxed),
        "cached_roots":cached_roots,"transient_definitions":transient,
        "ingress_owner_present":ingress_error.is_none().then_some(!ingress.is_empty()),
        "ingress_discovery_error":ingress_error,
        "scope":"decoded cache direct children and Swords/SwordFX transient definitions",
        "properties_captured":false,"original_resources_captured":false,"atomic_snapshot":false,
        "process_writes":0,"engine_calls":0,"script_execution":0,
        "active_session_verified":false,"native_render_verified":false,"full_skin_verified":false,
    });
    save(&directory, "inputs.json", &serde_json::to_vec_pretty(&report).unwrap());
    if !capture_slash {
        return;
    }

    let template = child(cache, &cached, "PrinceSlash");
    assert_eq!(template.class().unwrap(), "Part");
    let mut records = Vec::new();
    capture_hierarchy(template, cache.address, "PrinceSlash".into(), 0, &mut records);
    assert_eq!(records.len(), 10);
    for (class, expected) in [("Part", 1), ("Attachment", 2), ("ParticleEmitter", 5), ("Sound", 2)] {
        assert_eq!(records.iter().filter(|record| record["class"] == class).count(), expected);
    }
    for path in [
        "Attachment/RealLa",
        "Attachment/Specs1",
        "Attachment/Specs2",
        "att2/Specs2",
        "att2/chb",
    ] {
        assert!(records.iter().any(|record| record["path"] == format!("PrinceSlash/{path}")
            && record["class"] == "ParticleEmitter"));
    }
    for record in &records {

        let node = Instance::new(&reader, record["address"].as_u64().unwrap() as usize);
        assert_eq!(node.parent().unwrap().map(|value| value.address), Some(record["parent"].as_u64().unwrap() as usize));
        assert_eq!(node.name().unwrap(), record["name"].as_str().unwrap());
        assert_eq!(node.class().unwrap(), record["class"].as_str().unwrap());

    }
    assert_eq!(read_value::<usize>(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap(), fake);
    assert_eq!(read_value::<usize>(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap(), model);
    assert_eq!(read_value::<usize>(&reader, players.address + offsets::player::local_player()).unwrap(), player);
    assert_eq!(read_value::<u64>(&reader, player + offsets::player::user_id()).unwrap(), input.user_id);
    assert_eq!(read_value::<u64>(&reader, model + offsets::data_model::place_id()).unwrap(), input.place_id);
    assert_eq!(storage.parent().unwrap().map(|value| value.address), Some(model));
    assert_eq!(cache.parent().unwrap().map(|value| value.address), Some(storage.address));
    assert_eq!(local.parent().unwrap().map(|value| value.address), Some(players.address));
    assert_eq!(gui.parent().unwrap().map(|value| value.address), Some(player));
    for owner in &ingress {

        assert_eq!(owner.parent().unwrap().map(|value| value.address), Some(gui.address));
        assert_eq!(owner.name().unwrap(), "ReplicatedInstances");

    }
    reader.check().unwrap();
    let report = json!({
        "pid":input.pid,"creation":input.creation,"binary_sha256":hash,"offset_version":version,
        "user_id":input.user_id,"place_id":input.place_id,"data_model":model,"cache":cache.address,
        "reads":reader.reads.load(Ordering::Relaxed),"bytes":reader.bytes.load(Ordering::Relaxed),"nodes":records,
        "cached_roots":cached_roots,"transient_definitions":transient,
        "ingress_owner_present":ingress_error.is_none().then_some(!ingress.is_empty()),
        "ingress_discovery_error":ingress_error,
        "properties_captured":false,"original_resources_captured":false,"atomic_snapshot":false,
        "process_writes":0,"engine_calls":0,"script_execution":0,
        "active_session_verified":false,"native_render_verified":false,"full_skin_verified":false,
    });
    save(&directory, "hierarchy.json", &serde_json::to_vec_pretty(&report).unwrap());

}
