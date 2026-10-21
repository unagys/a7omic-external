use super::*;

#[path = "mech_capture.rs"]
mod mech_capture;

use std::fs;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{FILETIME, HANDLE, STILL_ACTIVE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
};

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
        // safety: this owned query handle stays open and every output points to initialized local storage.
        unsafe {

            GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
                .map_err(|error| error.to_string())?;
            GetExitCodeProcess(handle, &mut code).map_err(|error| error.to_string())?;

        }
        let observed = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
        if observed != self.creation || code != STILL_ACTIVE.0 as u32 {
            return Err("Native source process identity changed".into());
        }
        Ok(())

    }
}

impl ProcessIo for Reader {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), crate::process::ProcessError> {

        use crate::process::ProcessError;
        self.check().map_err(ProcessError::Identity)?;
        if address < 0x10000
            || buffer.len() > 65536
            || address.checked_add(buffer.len()).is_none_or(|end| end >= 0x8000_0000_0000)
            || self.reads.fetch_add(1, Ordering::Relaxed) >= 8192
            || self.bytes.fetch_add(buffer.len(), Ordering::Relaxed) + buffer.len() > 4 * 1024 * 1024
        {
            return Err(ProcessError::Identity("Native source read budget exceeded".into()));
        }
        let mut transferred = 0;
        // safety: the read-only process handle is owned and the output buffer spans exactly buffer.len() bytes.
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

fn identity(node: &Node) -> Value {

    json!({"address":node.address,"parent":node.parent,"name":node.name,"class":node.class})

}

fn content(reader: &Reader, address: usize) -> Value {

    let header = native::read(reader, address, 48).unwrap();
    let source = u32::from_le_bytes(header[..4].try_into().unwrap());
    let kind = u16::from_le_bytes(header[8..10].try_into().unwrap());
    let length = u64::from_le_bytes(header[32..40].try_into().unwrap()) as usize;
    let capacity = u64::from_le_bytes(header[40..48].try_into().unwrap()) as usize;
    let mut value = json!({"address":address,"source_type":source,"uri_kind":kind,
        "header_hex":header.iter().map(|byte|format!("{byte:02x}")).collect::<String>()});
    if source == 1 && capacity <= 127 && length <= capacity {

        let bytes = if capacity < 16 {
            header[16..32].to_vec()
        } else {

            let mut bytes = vec![0; capacity + 1];
            reader
                .read_bytes(u64::from_le_bytes(header[16..24].try_into().unwrap()) as usize, &mut bytes)
                .unwrap();
            bytes

        };
        if bytes[length] == 0 {

            value["uri"] = String::from_utf8(bytes[..length].to_vec()).unwrap().into();
            value["capacity"] = capacity.into();
            value["inline"] = (capacity < 16).into();

        }

    }
    value

}

fn replicated_inputs(reader: &Reader, player: usize, directory: &std::path::Path) -> Value {

    let mut owners = vec![node(reader, player).unwrap()];
    let mut parent = player;
    let mut passes = Vec::new();
    for (name, class) in [("PlayerGui", "PlayerGui"), ("ReplicatedInstances", "Folder")] {

        let nodes = Instance::new(reader, parent)
            .children_complete(4096)
            .unwrap()
            .into_iter()
            .filter_map(|child| {

                passes.push(json!({"parent":parent,"child":child.address}));
                if child.name().unwrap() != name {
                    return None;
                }
                let child = node(reader, child.address).unwrap();
                assert_eq!(child.parent, parent, "Replicated input child changed parent");
                (child.class == class).then_some(child)

            })
            .collect::<Vec<_>>();
        let matches = nodes.iter().filter(|child| child.class == class && child.name == name).collect::<Vec<_>>();
        assert!(matches.len() <= 1, "Replicated input parent is ambiguous");
        let Some(owner) = matches.first() else {

            for owner in &owners {
                assert!(node(reader, owner.address).unwrap() == *owner);
            }
            return json!({"present":false,"missing_class":class,"missing_name":name,
                "parents":owners.iter().map(identity).collect::<Vec<_>>(),"discovery_child_count":passes.len()});

        };
        parent = owner.address;
        owners.push(node(reader, parent).unwrap());

    }
    let collections = children(reader, parent).unwrap();
    let mut records = Vec::new();
    let mut total = 0usize;
    for name in ["Swords", "SwordAccessories"] {

        let matches =
            collections.iter().filter(|child| child.name == name && child.class == "Folder").collect::<Vec<_>>();
        assert!(matches.len() <= 1, "Replicated input collection is ambiguous");
        let Some(collection) = matches.first() else {

            records.push(json!({"collection":name,"present":false}));
            continue;

        };
        owners.push(node(reader, collection.address).unwrap());
        let definitions = children(reader, collection.address).unwrap();
        assert!(definitions.len() <= 32, "Replicated input definition bound exceeded");
        for definition in definitions {

            let mut record = identity(&definition);
            record["collection"] = name.into();
            if definition.class == "StringValue" {

                let address = definition.address.checked_add(offsets::misc::value()).unwrap();
                let header = native::read(reader, address, 32).unwrap();
                let length = u64::from_le_bytes(header[16..24].try_into().unwrap()) as usize;
                let capacity = u64::from_le_bytes(header[24..32].try_into().unwrap()) as usize;
                record["value_address"] = address.into();
                record["length"] = length.into();
                record["capacity"] = capacity.into();
                record["length_within_current_writer_limit"] = (length <= 255).into();
                assert!(length <= 65_536 && length <= capacity && capacity <= 1024 * 1024,
                    "Replicated input string layout exceeds its bound");
                total = total.checked_add(length).unwrap();
                assert!(total <= 256 * 1024, "Replicated input payload total exceeds its bound");
                let storage = if capacity < 16 {
                    address
                } else {
                    u64::from_le_bytes(header[..8].try_into().unwrap()) as usize
                };
                let mut bytes = vec![0; length];
                reader.read_bytes(storage, &mut bytes).unwrap();
                let mut repeated = vec![0; length];
                reader.read_bytes(storage, &mut repeated).unwrap();
                assert_eq!(bytes, repeated, "Replicated input changed while reading");
                assert_eq!(native::read(reader, address, 32).unwrap(), header);
                record["storage_address"] = storage.into();
                record["sha256"] = format!("{:x}", Sha256::digest(&bytes)).into();
                record["json_valid"] = serde_json::from_slice::<Value>(&bytes).is_ok().into();
                let file = format!("input_{}.bin", records.len());
                use std::io::Write;
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(directory.join(&file))
                    .unwrap()
                    .write_all(&bytes)
                    .unwrap();
                record["file"] = file.into();

            }
            owners.push(definition);
            records.push(record);

        }

    }
    for owner in &owners {
        assert!(node(reader, owner.address).unwrap() == *owner);
    }
    json!({"present":true,"parents":owners.iter().map(identity).collect::<Vec<_>>(),"records":records,
        "payload_bytes":total,"discovery_child_count":passes.len(),"process_writes":0,
        "engine_calls":0,"atomic_snapshot":false})

}

fn decoded_models(reader: &Reader, storage: usize) -> Value {

    let storage_owner = node(reader, storage).unwrap();
    assert_eq!(storage_owner.class, "ReplicatedStorage");
    let children = Instance::new(reader, storage).children_complete(4096).unwrap();
    let mut matches = Vec::new();
    for child in children {
        if child.name().unwrap() == "DeserializedInstances" {

            let owner = node(reader, child.address).unwrap();
            assert_eq!(owner.parent, storage);
            matches.push(owner);

        }
    }
    assert!(matches.len() <= 1, "Decoded model cache is ambiguous");
    let Some(cache) = matches.first() else {

        assert!(node(reader, storage).unwrap() == storage_owner);
        return json!({"present":false,"storage":identity(&storage_owner)});

    };
    assert_eq!(cache.class, "Folder");
    let models = Instance::new(reader, cache.address).children_complete(64).unwrap();
    let mut owners = vec![storage_owner, node(reader, cache.address).unwrap()];
    let mut records = Vec::new();
    for model in models {

        let root = node(reader, model.address).unwrap();
        assert_eq!(root.parent, cache.address);
        let mut record = identity(&root);
        if matches!(root.class.as_str(), "Model" | "Folder") {

            let nodes = Instance::new(reader, root.address).children_complete(64).unwrap();
            let mut direct = Vec::new();
            for child in nodes {

                let owner = node(reader, child.address).unwrap();
                assert_eq!(owner.parent, root.address);
                direct.push(identity(&owner));
                owners.push(owner);

            }
            record["direct_children"] = direct.into();

        }
        records.push(record);
        owners.push(root);

    }
    for owner in &owners {
        assert!(node(reader, owner.address).unwrap() == *owner);
    }
    json!({"present":true,"records":records,"process_writes":0,"engine_calls":0,
        "atomic_snapshot":false,"full_mount_verified":false})

}

#[test]
#[ignore = "explicit read-only native source capture; requires a pinned owned input and current Player"]
fn capture_current_body_atlas_and_accessory_mounts() {

    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SOURCE_DIR").expect("Source directory is required"));
    assert!(directory.is_absolute());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    let binary_sha256 = format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap()));
    let version = match binary_sha256.as_str() {

        executable_sha256 => "version-cec3ad5889b447cf",
        "079449981533a8a369345256b6b3f28c570f1da31a42cd066135529f952273a2" => "version-02c37bc51a384b8f",
        _ => panic!("Native capture executable is not pinned"),

    };
    assert_eq!(offsets::version_for_binary_sha256(&binary_sha256), Some(version));
    offsets::activate_version(offsets::version_index(version).unwrap());
    assert_eq!(offsets::active_version(), version);
    let capture_content = version == "version-cec3ad5889b447cf";
    let offset_bytes = fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("offsets/__offsets.json")).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&offset_bytes)), "e5a9cba70e730aeb358c642f98cb7903a9651801d7290a8b4831c0c6e915e719");
    let offset_table: Value = serde_json::from_slice(&offset_bytes).unwrap();
    let weld_part0 = offset_table["Offsets"]["Weld"]["Part0"].as_u64().unwrap() as usize;
    let weld_part1 = offset_table["Offsets"]["Weld"]["Part1"].as_u64().unwrap() as usize;
    // safety: OpenProcess creates a new query/read handle; ownership transfers once to OwnedHandle.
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
    let mut header = vec![0; 4096];
    reader.read_bytes(input.module_base, &mut header).unwrap();
    assert_eq!(&header[..2], b"MZ");
    let nt = u32::from_le_bytes(header[60..64].try_into().unwrap()) as usize;
    assert_eq!(&header[nt..nt + 4], b"PE\0\0");
    assert_eq!(u16::from_le_bytes(header[nt + 4..nt + 6].try_into().unwrap()), 0x8664);
    assert_eq!(u32::from_le_bytes(header[nt + 80..nt + 84].try_into().unwrap()) as usize, input.module_size);
    let fake = pointer(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap();
    let model = pointer(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap();
    assert_eq!(node(&reader, model).unwrap().class, "DataModel");
    assert_eq!(pointer(&reader, model + offsets::data_model::place_id()).unwrap() as u64, input.place_id);
    let services = Instance::new(&reader, model).children_complete(256).unwrap();
    let services = services.into_iter().map(|child| (child.address, child.class().unwrap())).collect::<Vec<_>>();
    let players = services.iter().filter(|(_, class)| class == "Players").collect::<Vec<_>>();
    assert_eq!(players.len(), 1);
    let players = node(&reader, players[0].0).unwrap();
    let storage = services.iter().filter(|(_, class)| class == "ReplicatedStorage").collect::<Vec<_>>();
    assert_eq!(storage.len(), 1);
    let storage = node(&reader, storage[0].0).unwrap();
    assert_eq!(storage.parent, model);
    assert_eq!(players.parent, model);
    let player = pointer(&reader, players.address + offsets::player::local_player()).unwrap();
    assert_eq!(node(&reader, player).unwrap().class, "Player");
    assert_eq!(pointer(&reader, player + offsets::player::user_id()).unwrap() as u64, input.user_id);
    let character_field = player + offsets::player::model_instance();
    let character = pointer(&reader, character_field).unwrap();
    let root = node(&reader, character).unwrap();
    assert_eq!(root.class, "Model");
    let roots = children(&reader, character).unwrap();
    let mut records = Vec::new();
    let mut owners = Vec::new();
    let mut pending = roots
        .iter()
        .filter(|node| matches!(node.class.as_str(), "Accessory" | "CharacterMesh")
            || node.name == "Head" || node.name == "Base Sword")
        .map(|node| (node.address, 0))
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    while let Some((address, depth)) = pending.pop() {

        assert!(seen.insert(address) && seen.len() <= 128 && depth <= 4);
        let owner = node(&reader, address).unwrap();
        let mut record = identity(&owner);
        match (capture_content, owner.class.as_str()) {

            (true, "CharacterMesh") => {

                record["body_part"] =
                    u32::from_le_bytes(native::read(&reader, address + 0x138, 4).unwrap().try_into().unwrap()).into();
                record["base_texture"] = content(&reader, address + 0xa8);
                record["mesh"] = content(&reader, address + 0xd8);
                record["overlay_texture"] = content(&reader, address + 0x108);

            }
            (true, "SpecialMesh") => {

                record["mesh"] = content(&reader, address + 0xd8);
                record["texture"] = content(&reader, address + 0x108);

            }
            (true, "MeshPart") => {

                record["mesh"] = content(&reader, address + 0x2f0);
                record["texture"] = content(&reader, address + 0x320);

            }
            (true, "Weld" | "Motor6D") => {

                record["part0"] = pointer(&reader, address + weld_part0).unwrap().into();
                record["part1"] = pointer(&reader, address + weld_part1).unwrap().into();

            }
            _ => {}

        }
        if depth < 4 && matches!(owner.class.as_str(), "Accessory" | "Model" | "Part" | "MeshPart") {
            pending.extend(children(&reader, address).unwrap().into_iter().map(|node| (node.address, depth + 1)));
        }
        records.push(record);
        owners.push(owner);

    }
    let replicated = if capture_content {
        replicated_inputs(&reader, player, &directory)
    } else {
        json!({"skipped":true,"reason":"This build is limited to owning-model metadata; raw string/content layout is unverified"})
    };
    let decoded = decoded_models(&reader, storage.address);
    for owner in owners {
        assert!(node(&reader, owner.address).unwrap() == owner);
    }
    assert!(node(&reader, character).unwrap() == root);
    assert!(node(&reader, storage.address).unwrap() == storage);
    assert_eq!(pointer(&reader, character_field).unwrap(), character);
    reader.check().unwrap();
    let result = json!({"pid":input.pid,"creation":input.creation,"binary_sha256":binary_sha256,
        "offset_version":offsets::active_version(),"module_base":input.module_base,"data_model":model,"player":player,
        "character":identity(&root),"root_children":roots.iter().map(identity).collect::<Vec<_>>(),"records":records,
        "replicated_inputs":replicated,
        "decoded_models":decoded,
        "content_layout_captured":capture_content,
        "reads":reader.reads.load(Ordering::Relaxed),"bytes":reader.bytes.load(Ordering::Relaxed),
        "query_read_only":true,"process_writes":0,"engine_calls":0,"serial_ownership_fences_match":true,
        "atomic_snapshot":false,"full_avatar_verified":false});
    use std::io::Write;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(directory.join("source.json"))
        .unwrap()
        .write_all(&serde_json::to_vec_pretty(&result).unwrap())
        .unwrap();
    println!("Captured {} bounded source records through a query/read-only handle", result["records"].as_array().unwrap().len());

}

#[test]
#[ignore = "explicit read-only renderer capture; requires a pinned owned input and current Player"]
fn capture_current_sword_refresh_state() {

    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SOURCE_DIR").expect("Source directory is required"));
    assert!(directory.is_absolute());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap())), executable_sha256);
    offsets::activate_version(offsets::version_index("version-cec3ad5889b447cf").unwrap());
    // safety: the new query/read handle transfers exactly once into the owned handle.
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
    let mut header = vec![0; 4096];
    reader.read_bytes(input.module_base, &mut header).unwrap();
    assert_eq!(&header[..2], b"MZ");
    let nt = u32::from_le_bytes(header[60..64].try_into().unwrap()) as usize;
    assert!(nt <= header.len() - 84);
    assert_eq!(&header[nt..nt + 4], b"PE\0\0");
    assert_eq!(u16::from_le_bytes(header[nt + 4..nt + 6].try_into().unwrap()), 0x8664);
    assert_eq!(u32::from_le_bytes(header[nt + 80..nt + 84].try_into().unwrap()) as usize, input.module_size);
    let fake = pointer(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap();
    let model = pointer(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap();
    assert_eq!(pointer(&reader, model + offsets::data_model::place_id()).unwrap() as u64, input.place_id);
    let services = Instance::new(&reader, model).children_complete(256).unwrap();
    let services = services.into_iter().map(|instance| node(&reader, instance.address).unwrap()).collect::<Vec<_>>();
    let players = exact(&services, "Players", "Players").unwrap();
    let workspace = exact(&services, "Workspace", "Workspace").unwrap();
    let player = pointer(&reader, players.address + offsets::player::local_player()).unwrap();
    let account_field = player + offsets::player::user_id();
    let character_field = player + offsets::player::model_instance();
    assert_eq!(pointer(&reader, account_field).unwrap() as u64, input.user_id);
    let root = node(&reader, pointer(&reader, character_field).unwrap()).unwrap();
    assert_eq!(root.class, "Model");
    let roots = children(&reader, root.address).unwrap();
    let sword = exact(&roots, "Base Sword", "Model").unwrap();
    let parts = children(&reader, sword.address).unwrap();
    let mesh = exact(&parts, "KatanaMesh", "MeshPart").unwrap();
    let mut scene = Scene {
        character: root.address,
        head: 0,
        fences: BTreeMap::new(),
        inputs: Transaction::default(),
        flags: Vec::new(),
    };
    scene.fence(&reader, character_field).unwrap();
    scene.fence(&reader, account_field).unwrap();
    scene.fence(&reader, model + offsets::data_model::place_id()).unwrap();
    for owner in [&root, sword, mesh] {
        scene.owner(&reader, owner).unwrap();
    }
    if root.parent != workspace.address {

        let folder = node(&reader, root.parent).unwrap();
        assert_eq!(folder.parent, workspace.address);
        assert_eq!(folder.class, "Folder");
        scene.owner(&reader, &folder).unwrap();

    }
    let image = input.module_base..input.module_base.checked_add(input.module_size).unwrap();
    let cluster = scene.binding(&reader, &image, mesh, &[mesh]).unwrap();
    let flags = u32::from_le_bytes(native::read(&reader, cluster + 0x170, 4).unwrap().try_into().unwrap());
    let scene_owner = pointer(&reader, cluster + 0x10).unwrap();
    let queue = pointer(&reader, scene_owner + 0xb40).unwrap();
    let queue_shape = native::read(&reader, queue + 0x120, 8).unwrap();
    scene.fence(&reader, cluster + 0x10).unwrap();
    scene.fence(&reader, scene_owner + 0xb40).unwrap();
    scene.check(&reader).unwrap();
    reader.check().unwrap();
    let report = json!({"pid":input.pid,"creation":input.creation,"player_sha256":executable_sha256,
        "character":identity(&root),"sword":identity(sword),"mesh":identity(mesh),"cluster":cluster,
        "flags":flags,"scene_owner":scene_owner,"queue":queue,
        "queue_count":u32::from_le_bytes(queue_shape[..4].try_into().unwrap()),
        "queue_capacity":u32::from_le_bytes(queue_shape[4..8].try_into().unwrap()),
        "target_foreground":crate::process::is_target_foreground(),
        "fence_count":scene.fences.len(),"reads":reader.reads.load(Ordering::Relaxed),
        "bytes":reader.bytes.load(Ordering::Relaxed),"process_writes":0,"engine_calls":0,
        "atomic_snapshot":false,"refresh_consumed_verified":false,"full_avatar_verified":false});
    use std::io::Write;
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(directory.join("refresh_state.json"))
        .unwrap()
        .write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    println!("Captured the owned sword renderer and native queue; no mutation");

}

#[test]
#[ignore = "explicit read-only description capture; requires a pinned owned input and current Player"]
fn capture_current_description_child() {

    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SOURCE_DIR").expect("Source directory is required"));
    assert!(directory.is_absolute());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap())), executable_sha256);
    offsets::activate_version(offsets::version_index("version-cec3ad5889b447cf").unwrap());
    // safety: the new query/read handle transfers exactly once into the owned handle.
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
    let mut header = vec![0; 4096];
    reader.read_bytes(input.module_base, &mut header).unwrap();
    assert_eq!(&header[..2], b"MZ");
    let nt = u32::from_le_bytes(header[60..64].try_into().unwrap()) as usize;
    assert!(nt <= header.len() - 84);
    assert_eq!(&header[nt..nt + 4], b"PE\0\0");
    assert_eq!(u16::from_le_bytes(header[nt + 4..nt + 6].try_into().unwrap()), 0x8664);
    assert_eq!(u32::from_le_bytes(header[nt + 80..nt + 84].try_into().unwrap()) as usize, input.module_size);
    let fake = pointer(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap();
    let model = pointer(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap();
    assert_eq!(pointer(&reader, model + offsets::data_model::place_id()).unwrap() as u64, input.place_id);
    let services = Instance::new(&reader, model).children_complete(256).unwrap();
    let services = services.into_iter().map(|instance| node(&reader, instance.address).unwrap()).collect::<Vec<_>>();
    let players = exact(&services, "Players", "Players").unwrap();
    let workspace = exact(&services, "Workspace", "Workspace").unwrap();
    let player = pointer(&reader, players.address + offsets::player::local_player()).unwrap();
    let account_field = player + offsets::player::user_id();
    let character_field = player + offsets::player::model_instance();
    assert_eq!(pointer(&reader, account_field).unwrap() as u64, input.user_id);
    let root = node(&reader, pointer(&reader, character_field).unwrap()).unwrap();
    assert_eq!(root.class, "Model");
    let roots = children(&reader, root.address).unwrap();
    let humanoid = exact_class(&roots, "Humanoid").unwrap();
    let mut scene = Scene {
        character: root.address,
        head: 0,
        fences: BTreeMap::new(),
        inputs: Transaction::default(),
        flags: Vec::new(),
    };
    scene.fence(&reader, character_field).unwrap();
    scene.fence(&reader, account_field).unwrap();
    scene.fence(&reader, model + offsets::data_model::place_id()).unwrap();
    for owner in [&root, humanoid] {
        scene.owner(&reader, owner).unwrap();
    }
    if root.parent != workspace.address {

        let folder = node(&reader, root.parent).unwrap();
        assert_eq!(folder.parent, workspace.address);
        assert_eq!(folder.class, "Folder");
        scene.owner(&reader, &folder).unwrap();

    }
    let nodes = children(&reader, humanoid.address).unwrap();
    let descriptions = nodes.iter().filter(|child| child.class == "HumanoidDescription").collect::<Vec<_>>();
    assert!(descriptions.len() <= 1, "Description child is ambiguous");
    let mut description = json!({"available":false});
    if let Some(owner) = descriptions.first() {

        scene.owner(&reader, owner).unwrap();
        let descriptor = pointer(&reader, owner.address + offsets::instance::class_descriptor()).unwrap();
        assert_eq!(descriptor, input.module_base + 0x8b39d40);
        let copied_object = pointer(&reader, field(owner.address, 8).unwrap()).unwrap();
        let copied_control = pointer(&reader, field(owner.address, 0x10).unwrap()).unwrap();
        scene.fence(&reader, field(owner.address, 8).unwrap()).unwrap();
        scene.fence(&reader, field(owner.address, 0x10).unwrap()).unwrap();
        assert_eq!(copied_object, owner.address, "Description copy source differs from its published child");
        assert!(copied_control >= 0x10000);
        let humanoid_descriptor = pointer(&reader, humanoid.address + offsets::instance::class_descriptor()).unwrap();
        let table_field = field(humanoid_descriptor, 0xd0).unwrap();
        let header = native::read(&reader, table_field, 24).unwrap();
        let table = usize::from_le_bytes(header[..8].try_into().unwrap());
        let count = usize::from_le_bytes(header[8..16].try_into().unwrap());
        let capacity = usize::from_le_bytes(header[16..24].try_into().unwrap());
        assert!(count <= capacity && capacity <= 256 && count > 0);
        for offset in [0, 8, 16] {
            scene.fence(&reader, field(table_field, offset).unwrap()).unwrap();
        }
        let mut rows = vec![0; count * 16];
        reader.read_bytes(table, &mut rows).unwrap();
        let mut applied = Vec::new();
        for row in rows.chunks_exact(16) {

            let member = usize::from_le_bytes(row[..8].try_into().unwrap());
            let name = pointer(&reader, field(member, 8).unwrap()).unwrap();
            if crate::sdk::read_string(&reader, name).unwrap() != "GetAppliedDescription" {
                continue;
            }
            assert_eq!(member, input.module_base + 0x839a5f0);
            assert_eq!(pointer(&reader, field(member, 0x30).unwrap()).unwrap(), humanoid_descriptor);
            assert_eq!(pointer(&reader, field(member, 0x90).unwrap()).unwrap(), input.module_base + 0x180a470);
            for offset in [8, 0x30, 0x90] {
                scene.fence(&reader, field(member, offset).unwrap()).unwrap();
            }
            applied.push(json!({"descriptor_rva":0x839a5f0,"member_rva":0x180a470,
                "member_adjustment_semantics_verified":false,"method_invoked":false}));

        }
        assert_eq!(applied.len(), 1, "The description-copy binding is missing or ambiguous");
        let mut copy_code = Vec::new();
        for (role, rva, size, expected) in [
            (
                "GetAppliedDescription",
                0x180a470,
                1024,
                "fffe30882493df9af8ff7bd5302140c91abdee0f2f3d500c5e493f04ab2135df",
            ),
            (
                "description_child_lookup",
                0x1826e50,
                512,
                "67414307bdf6eb27f4cae56657da0a8166a4ea70603f0cb3a9572ed71e9cc828",
            ),
            ("description_class", 0xf65e30, 64, ""),
        ] {

            let address = input.module_base + rva;
            let mut bytes = vec![0; size];
            let mut repeated = vec![0; size];
            let read = reader.read_bytes(address, &mut bytes).and_then(|_| reader.read_bytes(address, &mut repeated));
            if let Err(error) = read {

                copy_code.push(json!({"role":role,"address":address,"rva":rva,"bytes":size,
                    "read_error":error.to_string(),"matches_retained_code":false,"function_extent_verified":false}));
                continue;

            }
            assert_eq!(bytes, repeated);
            let digest = format!("{:x}", Sha256::digest(&bytes));
            if !expected.is_empty() {
                assert_eq!(digest, expected, "The current description-copy code differs from retained evidence");
            }
            copy_code.push(json!({"role":role,"address":address,"rva":rva,"bytes":size,"sha256":digest,
                "code_hex":bytes.iter().map(|byte|format!("{byte:02x}")).collect::<String>(),
                "matches_retained_code":!expected.is_empty(),"function_extent_verified":false}));

        }
        let description_nodes = children(&reader, owner.address).unwrap();
        let mut body_parts = Vec::new();
        for child in &description_nodes {

            scene.owner(&reader, child).unwrap();
            if child.class == "BodyPartDescription" {

                let asset_field = field(child.address, 0xd0).unwrap();
                let selector_field = field(child.address, 0xe4).unwrap();
                let asset_id = u64::from_le_bytes(native::read(&reader, asset_field, 8).unwrap().try_into().unwrap());
                let selector =
                    i32::from_le_bytes(native::read(&reader, selector_field, 4).unwrap().try_into().unwrap());
                scene.fence(&reader, asset_field).unwrap();
                scene.fence(&reader, selector_field).unwrap();
                body_parts.push(json!({"owner":identity(child),"asset_id":asset_id,"selector":selector,
                    "layout_source":"current Head getter and lookup helper","setter_verified":false}));

            }

        }
        let mut head_code = vec![0; 64];
        let head_getter = reader.read_bytes(input.module_base + 0xf62d80, &mut head_code);
        let head_capture = match head_getter {

            Ok(()) => {

                let mut repeated = vec![0; 64];
                reader.read_bytes(input.module_base + 0xf62d80, &mut repeated).unwrap();
                assert_eq!(repeated, head_code);
                json!({"rva":0xf62d80,"bytes":64,"body_extent":"unknown",
                    "sha256":format!("{:x}",Sha256::digest(&head_code)),
                    "code_hex":head_code.iter().map(|byte|format!("{byte:02x}")).collect::<String>()})

            }
            Err(error) => json!({"rva":0xf62d80,"read_error":error.to_string()}),

        };
        let mut fields = Vec::new();
        let adapter = native::read(&reader, input.module_base + 0x7a8fa0, 21);
        let adapter_expected = [
            0x48, 0x8b, 0x41, 0x08, 0x45, 0x33, 0xc0, 0x48, 0x85, 0xd2, 0x48, 0x8d, 0x8a, 0xa0, 0, 0, 0, 0x49, 0x0f,
            0x44, 0xc8,
        ];
        for (name, offset, getter_rva, expected) in [
            ("Shirt", 0x110, 0x7c2d00, [0x48, 0x8b, 0x41, 0x70, 0xc3]),
            ("Pants", 0x100, 0x7c3180, [0x48, 0x8b, 0x41, 0x60, 0xc3]),
        ] {

            let address = field(owner.address, offset).unwrap();
            let value = u64::from_le_bytes(native::read(&reader, address, 8).unwrap().try_into().unwrap());
            scene.fence(&reader, address).unwrap();
            let getter = native::read(&reader, input.module_base + getter_rva, expected.len());
            let verified = adapter.as_ref().is_ok_and(|bytes| bytes == &adapter_expected)
                && getter.as_ref().is_ok_and(|bytes| bytes == &expected)
                && value <= 9_007_199_254_740_991;
            fields.push(json!({"name":name,"address":address,"value":value,"getter_rva":getter_rva,
                "getter_read_error":getter.as_ref().err(),"adapter_read_error":adapter.as_ref().err(),
                "getter_layout_verified":verified}));

        }
        description = json!({"available":true,"owner":identity(owner),"fields":fields,"body_parts":body_parts,
            "children":description_nodes.iter().map(identity).collect::<Vec<_>>(),"head_getter":head_capture,
            "copy_pair":{"object":copied_object,"control":copied_control,"object_is_published_child":true,
                "reference_ownership_modified":false},"copy_binding":applied,"copy_code":copy_code,
            "copy_source_verified":false,"class_descriptor_rva":0x8b39d40});

    }
    let mut code_window = Value::Null;
    if let Ok(value) = std::env::var("A7MC_AVATAR_CODE_RVA") {

        let rva = usize::from_str_radix(value.trim_start_matches("0x"), 16).unwrap();
        let size = std::env::var("A7MC_AVATAR_CODE_BYTES").unwrap_or_else(|_| "512".into()).parse::<usize>().unwrap();
        assert!((1..=8192).contains(&size) && rva >= 0x1000);
        assert!(rva.checked_add(size).is_some_and(|end| end <= input.module_size));
        let address = input.module_base.checked_add(rva).unwrap();
        let mut bytes = vec![0; size];
        code_window = match reader.read_bytes(address, &mut bytes) {

            Ok(()) => {

                let mut repeated = vec![0; size];
                reader.read_bytes(address, &mut repeated).unwrap();
                assert_eq!(repeated, bytes);
                json!({"address":address,"rva":rva,"bytes":size,"function_extent_verified":false,
                    "sha256":format!("{:x}",Sha256::digest(&bytes)),
                    "code_hex":bytes.iter().map(|byte|format!("{byte:02x}")).collect::<String>()})

            }
            Err(error) => json!({"address":address,"rva":rva,"bytes":size,"read_error":error.to_string()}),

        };

    }
    scene.check(&reader).unwrap();
    reader.check().unwrap();
    let report = json!({"pid":input.pid,"creation":input.creation,"player_sha256":executable_sha256,
        "character":identity(&root),"humanoid":identity(humanoid),"description_child":description,"code_window":code_window,
        "reads":reader.reads.load(Ordering::Relaxed),"bytes":reader.bytes.load(Ordering::Relaxed),
        "process_writes":0,"engine_calls":0,"atomic_snapshot":false,"full_avatar_verified":false});
    use std::io::Write;
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(directory.join("description_child.json"))
        .unwrap()
        .write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    println!("Captured the current humanoid description child; no mutation");

}

#[cfg(debug_assertions)]
#[test]
#[ignore = "explicit development-native refresh and restoration trial; requires pinned inputs"]
fn refresh_current_sword_through_native_request() {

    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};
    use crate::auth::AuthControl;
    use crate::auth_services::AuthService;
    use crate::services::input::output::WindowsInput;

    assert_eq!(std::env::var("A7MC_DEV_NO_AUTH").as_deref(), Ok("1"));
    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SOURCE_DIR").expect("Source directory is required"));
    assert!(directory.is_absolute());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    let captured: Value = serde_json::from_slice(&fs::read(directory.join("refresh_state.json")).unwrap()).unwrap();
    let graph: Value = serde_json::from_slice(&fs::read(directory.join("graph.json")).unwrap()).unwrap();
    assert_eq!(captured["pid"], input.pid);
    assert_eq!(captured["creation"], input.creation);
    assert_eq!(graph["pid"], input.pid);
    assert_eq!(graph["creation"], input.creation);
    assert_eq!(format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap())), executable_sha256);
    // the same explicit debug authorization mode is used by the configured development launcher.
    let control = AuthControl::default();
    control.enable_dev_bypass();
    let auth = AuthService::new(control);
    let process = TargetProcess::attach(auth.clone()).unwrap();
    assert_eq!(process.pid, input.pid);
    assert_eq!(process.module_base, input.module_base);
    assert_eq!(process.module_size, input.module_size);
    assert_eq!(process.executable_path, input.player.to_str().unwrap());
    assert_eq!(process.identity_sha256(), executable_sha256);
    // safety: this separate owned query handle verifies the caller-pinned process birth throughout the trial.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, input.pid).unwrap() };
    let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    let reader = Reader {
        handle,
        creation: input.creation,
        reads: AtomicUsize::new(0),
        bytes: AtomicUsize::new(0),
    };
    reader.check().unwrap();
    let player = graph["graph"]["local_player"].as_u64().unwrap() as usize;
    assert_eq!(node(&process, player).unwrap().class, "Player");
    assert_eq!(pointer(&process, player + offsets::player::user_id()).unwrap() as u64, input.user_id);
    let root = node(&process, pointer(&process, player + offsets::player::model_instance()).unwrap()).unwrap();
    let sword = node(&process, captured["sword"]["address"].as_u64().unwrap() as usize).unwrap();
    let mesh = node(&process, captured["mesh"]["address"].as_u64().unwrap() as usize).unwrap();
    assert_eq!(identity(&root), captured["character"]);
    assert_eq!(identity(&sword), captured["sword"]);
    assert_eq!(identity(&mesh), captured["mesh"]);
    assert_eq!(sword.parent, root.address);
    assert_eq!(mesh.parent, sword.address);
    let mut scene = Scene {
        character: root.address,
        head: 0,
        fences: BTreeMap::new(),
        inputs: Transaction::default(),
        flags: Vec::new(),
    };
    for owner in [&root, &sword, &mesh] {
        scene.owner(&process, owner).unwrap();
    }
    scene.fence(&process, player + offsets::player::user_id()).unwrap();
    scene.fence(&process, player + offsets::player::model_instance()).unwrap();
    scene.fence_uri(&process, mesh.address + 0x2f0).unwrap();
    scene.fence_uri(&process, mesh.address + 0x320).unwrap();
    let zoom = std::env::var("A7MC_AVATAR_REFRESH_ZOOM").as_deref() == Ok("1");
    let mut camera = 0;
    if zoom {

        let roots = children(&process, root.address).unwrap();
        let head = exact(&roots, "Head", "Part").unwrap();
        scene.head = head.address;
        scene.owner(&process, head).unwrap();
        let parent = node(&process, root.parent).unwrap();
        let workspace = if parent.class == "Workspace" {
            parent
        } else {

            assert_eq!(parent.class, "Folder");
            scene.owner(&process, &parent).unwrap();
            node(&process, parent.parent).unwrap()

        };
        assert_eq!(workspace.class, "Workspace");
        scene.owner(&process, &workspace).unwrap();
        let camera_field = workspace.address + offsets::workspace::current_camera();
        scene.fence(&process, camera_field).unwrap();
        camera = pointer(&process, camera_field).unwrap();
        let owner = node(&process, camera).unwrap();
        assert_eq!(owner.class, "Camera");
        assert_eq!(owner.parent, workspace.address);
        scene.owner(&process, &owner).unwrap();

    }
    let distance = || -> Result<f32, String> {

        let mut positions = [[0.0f32; 3]; 2];
        for (position, offset) in positions.iter_mut().zip([0xc8 + 36, 0xf8 + 36]) {

            let bytes = native::read(&process, camera + offset, 12)?;
            for (value, bytes) in position.iter_mut().zip(bytes.chunks_exact(4)) {
                *value = f32::from_le_bytes(bytes.try_into().map_err(|_| "Camera sample is unavailable")?);
            }

        }
        let value = positions[0].iter().zip(positions[1]).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
        if !value.is_finite() || !(0.0..=128.0).contains(&value) {
            return Err("Camera sample exceeds its bound".into());
        }
        Ok(value)

    };
    let original_distance = if zoom { distance().unwrap() } else { 0.0 };
    let mut input_output = WindowsInput::with_auth(auth);
    let mut held: Option<(u16, u64)> = None;
    let mut zoom_stage = 0;
    let mut first_person_seen = false;
    let mut camera_samples = Vec::new();
    let image = input.module_base..input.module_base.checked_add(input.module_size).unwrap();
    let cluster = scene.binding(&process, &image, &mesh, &[&mesh]).unwrap();
    assert_eq!(cluster as u64, captured["cluster"].as_u64().unwrap());
    let address = cluster + 0x170;
    assert_eq!(native::read(&process, address, 4).unwrap(), [0; 4]);
    scene.flags.push(address);
    let current = || {

        reader.check()?;
        process.check_private_data(address, 4, false)?;
        scene.check(&process)

    };
    let output = directory.join("refresh_trial.json");
    assert!(!output.exists());
    let previous_window = unsafe { GetForegroundWindow() };
    let mut previous_pid = 0;
    // safety: the observed window is queried only, and the output is initialized local storage.
    unsafe {
        GetWindowThreadProcessId(previous_window, Some(&mut previous_pid));
    }
    // safety: the attached window has already been tied to the pinned process identity.
    let foreground_requested = unsafe { SetForegroundWindow(process.hwnd).as_bool() };
    let mut state = json!({"pid":input.pid,"creation":input.creation,"cluster":cluster,"scope":captured,
        "authorization_mode":"configured_development","attempted":false,"consumed":false,
        "restored":false,"engine_calls":0,"queue_writes":0,"asset_input_writes":0,
        "camera_refresh":zoom,"camera_original_distance":original_distance,
        "foreground_requested":foreground_requested,"full_avatar_verified":false,"visual_verified":false});
    fs::write(&output, serde_json::to_vec_pretty(&state).unwrap()).unwrap();
    let mut transitions = Vec::new();
    let mut foreground_samples = 0;
    let mut samples = 0;
    let start = Instant::now();
    state["attempted"] = true.into();
    fs::write(&output, serde_json::to_vec_pretty(&state).unwrap()).unwrap();
    let trial = (|| -> Result<(), String> {

        scene.refresh(&process, false, &current)?;
        while start.elapsed() < Duration::from_secs(if zoom { 15 } else { 10 }) {

            current()?;
            let flags = u32::from_le_bytes(native::read(&process, address, 4)?.try_into().unwrap());
            if transitions.last().is_none_or(|entry: &(u128, u32)| entry.1 != flags) {

                if transitions.len() >= 64 {
                    return Err("Native refresh transition bound exceeded".into());
                }
                transitions.push((start.elapsed().as_micros(), flags));

            }
            if flags == 0 {
                state["consumed"] = true.into();
            }
            if zoom {

                if process.target_foreground() != Some(true) {
                    return Err("The owned camera trial lost foreground".into());
                }
                let first_person = scene.first_person(&process)?;
                first_person_seen |= first_person;
                let observed = distance()?;
                if camera_samples.last().is_none_or(|entry: &(u128, f32, bool)| (entry.1 - observed).abs() > 0.1 || entry.2 != first_person) {

                    if camera_samples.len() >= 128 {
                        return Err("Camera transition bound exceeded".into());
                    }
                    camera_samples.push((start.elapsed().as_micros(), observed, first_person));

                }
                if zoom_stage == 0 && first_person {
                    zoom_stage = 1;
                }
                if zoom_stage == 1 && !first_person && observed + 0.001 >= original_distance.max(2.0) {
                    zoom_stage = 2;
                }
                let key = match zoom_stage { 0 => Some(u16::from(b'I')), 1 => Some(u16::from(b'O')), _ => None };
                if held.is_some_and(|(held_key, _)| Some(held_key) != key) {
                    input_output.end_game_hold(held.take().unwrap().1)?;
                }
                if let Some(key) = key {

                    if let Some((_, token)) = held {
                        if !input_output.renew_game_hold(token, process.hwnd.0 as usize)? {
                            held = None;
                        }
                    }
                    if held.is_none() {

                        let token = input_output.begin_game_hold(key, process.hwnd.0 as usize)?
                            .ok_or("The owned camera key was not accepted")?;
                        held = Some((key, token));

                    }

                }
                if zoom_stage == 2 && flags == 0 {
                    break;
                }

            }
            if process.target_foreground() == Some(true) {
                foreground_samples += 1;
            }
            samples += 1;
            // diagnostic sampling only; the native renderer continues on its own frame clock.
            std::thread::sleep(Duration::from_millis(50));

        }
        Ok(())

    })();
    let input_cleanup = held.take().map_or(Ok(()), |(_, token)| input_output.end_game_hold(token));
    let cleanup = (|| -> Result<u32, String> {

        current()?;
        if state["consumed"] == true {

            let deadline = Instant::now() + Duration::from_secs(2);
            loop {

                current()?;
                let flags = u32::from_le_bytes(native::read(&process, address, 4)?.try_into().unwrap());
                if flags == 0 {
                    return Ok(0);
                }
                if Instant::now() >= deadline {
                    return Err("Independent native work did not settle; its flags are preserved".into());
                }
                // the diagnostic waits for native work without clearing a later generation's request.
                std::thread::sleep(Duration::from_millis(1));

            }

        }
        let flags = u32::from_le_bytes(native::read(&process, address, 4)?.try_into().unwrap());
        if flags == 2 {

            current()?;
            if native::read(&process, address, 4)? != 2u32.to_le_bytes() {
                return Err("Native refresh changed before restoration".into());
            }
            process.check_private_data(address, 4, true)?;
            process.cleanup().write_bytes(address, &[0; 4]).map_err(|error| error.to_string())?;

        } else if flags != 0 {
            return Err("An independent native request is preserved".into());
        }
        current()?;
        Ok(u32::from_le_bytes(native::read(&process, address, 4)?.try_into().unwrap()))

    })();
    state["restored"] = json!(cleanup.as_ref().is_ok_and(|flags| *flags == 0));
    state["trial_error"] = json!(trial.as_ref().err());
    state["cleanup_error"] = json!(cleanup.as_ref().err());
    state["transitions"] = json!(transitions);
    state["duration_us"] = json!(start.elapsed().as_micros());
    state["samples"] = json!(samples);
    state["foreground_samples"] = json!(foreground_samples);
    state["input_cleanup_error"] = json!(input_cleanup.as_ref().err());
    state["camera_stage"] = json!(zoom_stage);
    state["first_person_seen"] = json!(first_person_seen);
    state["camera_samples"] = json!(camera_samples);
    state["camera_final_distance"] = json!(if zoom { distance().ok() } else { None });
    fs::write(&output, serde_json::to_vec_pretty(&state).unwrap()).unwrap();
    let mut observed_pid = 0;
    // safety: focus is restored only when the previous window still belongs to its observed owner.
    unsafe {

        GetWindowThreadProcessId(previous_window, Some(&mut observed_pid));
        if GetForegroundWindow() == process.hwnd && observed_pid == previous_pid && previous_pid != 0 {
            let _ = SetForegroundWindow(previous_window);
        }

    }
    trial.unwrap();
    cleanup.unwrap();
    input_cleanup.unwrap();
    if zoom {
        assert_eq!(zoom_stage, 2, "Camera refresh did not restore the observed view distance");
    }
    assert_eq!(state["restored"], true);
    assert_eq!(state["consumed"], true, "Native refresh was not consumed; restoration was completed");
    println!("Native request consumed and restored; complete visuals remain a separate gate");

}

#[cfg(debug_assertions)]
#[test]
#[ignore = "explicit owned-client pixel capture; requires pinned inputs and development authorization"]
fn capture_current_client_pixels() {

    use base64::Engine as _;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};
    use crate::auth::AuthControl;
    use crate::auth_services::AuthService;

    assert_eq!(std::env::var("A7MC_DEV_NO_AUTH").as_deref(), Ok("1"));
    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SOURCE_DIR").expect("Source directory is required"));
    assert!(directory.is_absolute());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    let output = directory.join("client.bmp");
    assert!(!output.exists());
    let control = AuthControl::default();
    control.enable_dev_bypass();
    let process = TargetProcess::attach(AuthService::new(control)).unwrap();
    assert_eq!(process.pid, input.pid);
    assert_eq!(process.identity_token(), input.creation);
    assert_eq!(process.executable_path, input.player.to_str().unwrap());
    assert_eq!(process.identity_sha256(), executable_sha256);
    let previous_window = unsafe { GetForegroundWindow() };
    let mut previous_pid = 0;
    // safety: focus changes are limited to the verified target and the previously observed window owner.
    unsafe {

        GetWindowThreadProcessId(previous_window, Some(&mut previous_pid));
        SetForegroundWindow(process.hwnd).ok().unwrap();

    }
    let capture = (|| -> Result<(), String> {

        std::thread::sleep(std::time::Duration::from_millis(500));
        if process.target_foreground() != Some(true) {
            return Err("The owned client is not foreground".into());
        }
        let bounds = process.client_bounds().ok_or("The owned client bounds are unavailable")?;
        let data =
            crate::platform::glass::capture_backdrop(bounds.x, bounds.y, bounds.width as i32, bounds.height as i32, 0)?;
        if process.target_foreground() != Some(true) || process.identity_token() != input.creation {
            return Err("The owned client changed during capture".into());
        }
        let encoded = data.strip_prefix("data:image/bmp;base64,").ok_or("Unexpected capture format")?;
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|error| error.to_string())?;
        use std::io::Write;
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&output)
            .and_then(|mut file| file.write_all(&bytes))
            .map_err(|error| error.to_string())?;
        fs::write(
            directory.join("client_capture.json"),
            serde_json::to_vec_pretty(&json!({
            "pid":input.pid,"creation":input.creation,"player_sha256":executable_sha256,
            "x":bounds.x,"y":bounds.y,"width":bounds.width,"height":bounds.height,
            "bmp_sha256":format!("{:x}",Sha256::digest(&bytes)),"process_writes":0,"engine_calls":0,
            "full_avatar_verified":false,"sword_visual_verified":false
        }))
            .unwrap(),
        )
        .map_err(|error| error.to_string())?;
        Ok(())

    })();
    let mut observed_pid = 0;
    // safety: the old owner is checked again before focus is restored.
    unsafe {

        GetWindowThreadProcessId(previous_window, Some(&mut observed_pid));
        if GetForegroundWindow() == process.hwnd && observed_pid == previous_pid && previous_pid != 0 {
            let _ = SetForegroundWindow(previous_window);
        }

    }
    capture.unwrap();
    println!("Captured only the owned client bounds; no process mutation");

}

#[cfg(debug_assertions)]
#[test]
#[ignore = "restore the recorded diagnostic camera distance through its existing zoom limit"]
fn restore_recorded_camera_distance() {

    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};
    use crate::auth::AuthControl;
    use crate::auth_services::AuthService;
    use crate::services::input::output::WindowsInput;

    assert_eq!(std::env::var("A7MC_DEV_NO_AUTH").as_deref(), Ok("1"));
    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SOURCE_DIR").expect("Source directory is required"));
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    let captured: Value = serde_json::from_slice(&fs::read(directory.join("refresh_trial.json")).unwrap()).unwrap();
    let graph: Value = serde_json::from_slice(&fs::read(directory.join("graph.json")).unwrap()).unwrap();
    assert_eq!(captured["pid"], input.pid);
    assert_eq!(captured["creation"], input.creation);
    assert_eq!(captured["input_cleanup_error"], Value::Null);
    let wanted = captured["camera_original_distance"].as_f64().unwrap() as f32;
    assert!(wanted.is_finite() && (2.0..=128.0).contains(&wanted));
    let output = directory.join("camera_restore.json");
    assert!(!output.exists());
    let control = AuthControl::default();
    control.enable_dev_bypass();
    let auth = AuthService::new(control);
    let process = TargetProcess::attach(auth.clone()).unwrap();
    assert_eq!(process.pid, input.pid);
    assert_eq!(process.identity_token(), input.creation);
    assert_eq!(process.identity_sha256(), executable_sha256);
    assert_eq!(process.executable_path, input.player.to_str().unwrap());
    let player = graph["graph"]["local_player"].as_u64().unwrap() as usize;
    assert_eq!(pointer(&process, player + offsets::player::user_id()).unwrap() as u64, input.user_id);
    let root = node(&process, pointer(&process, player + offsets::player::model_instance()).unwrap()).unwrap();
    assert_eq!(identity(&root), captured["scope"]["character"]);
    let parent = node(&process, root.parent).unwrap();
    let workspace = if parent.class == "Workspace" {
        parent
    } else {

        assert_eq!(parent.class, "Folder");
        node(&process, parent.parent).unwrap()

    };
    assert_eq!(workspace.class, "Workspace");
    let camera_field = workspace.address + offsets::workspace::current_camera();
    let camera = pointer(&process, camera_field).unwrap();
    assert_eq!(node(&process, camera).unwrap().class, "Camera");
    let minimum = f32::from_le_bytes(
        native::read(&process, player + offsets::player::min_zoom_distance(), 4)
            .unwrap()
            .try_into()
            .unwrap(),
    );
    let address = player + offsets::player::max_zoom_distance();
    let original = native::read(&process, address, 4).unwrap();
    let maximum = f32::from_le_bytes(original.as_slice().try_into().unwrap());
    assert!(minimum.is_finite() && maximum.is_finite() && minimum >= 0.0 && minimum <= wanted && wanted <= maximum && maximum <= 400.0);
    process.check_private_data(address, 4, true).unwrap();
    let current = || -> Result<(), String> {

        process.check_private_data(address, 4, false)?;
        if process.identity_token() != input.creation
            || process.pid != input.pid
            || pointer(&process, player + offsets::player::user_id())? as u64 != input.user_id
            || pointer(&process, player + offsets::player::model_instance())? != root.address
            || node(&process, root.address)? != root
            || pointer(&process, camera_field)? != camera
        {
            return Err("Recorded camera ownership changed".into());
        }
        Ok(())

    };
    let distance = || -> Result<f32, String> {

        let mut positions = [[0.0f32; 3]; 2];
        for (position, offset) in positions.iter_mut().zip([0xc8 + 36, 0xf8 + 36]) {

            let bytes = native::read(&process, camera + offset, 12)?;
            for (value, bytes) in position.iter_mut().zip(bytes.chunks_exact(4)) {
                *value = f32::from_le_bytes(bytes.try_into().map_err(|_| "Camera sample is unavailable")?);
            }

        }
        let value = positions[0].iter().zip(positions[1]).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
        if !value.is_finite() || !(0.0..=400.0).contains(&value) {
            return Err("Camera sample exceeds its bound".into());
        }
        Ok(value)

    };
    let mut patch =
        Transaction::new(vec![Patch::new(address, original.clone(), wanted.to_le_bytes().to_vec()).unwrap()]).unwrap();
    let previous = unsafe { GetForegroundWindow() };
    let mut previous_pid = 0;
    unsafe {
        GetWindowThreadProcessId(previous, Some(&mut previous_pid));
    }
    let mut state = json!({"pid":input.pid,"creation":input.creation,"camera":camera,"wanted":wanted,
        "original_minimum":minimum,"original_maximum":maximum,"distance_before":distance().unwrap(),
        "attempted":false,"limit_restored":false,"distance_restored":false,"engine_calls":0,"asset_input_writes":0});
    fs::write(&output, serde_json::to_vec_pretty(&state).unwrap()).unwrap();
    assert!(unsafe { SetForegroundWindow(process.hwnd).as_bool() });
    let mut keys = WindowsInput::with_auth(auth);
    let mut held = None;
    let start = Instant::now();
    state["attempted"] = true.into();
    fs::write(&output, serde_json::to_vec_pretty(&state).unwrap()).unwrap();
    let trial = (|| -> Result<(), String> {

        patch.apply(&process, &current, |address, expected, changed| {
            process.write_private_data(address, changed, || {

                current()?;
                if native::read(&process, address, expected.len())? != expected {
                    return Err("An independent camera limit is preserved".into());
                }
                Ok(())

            })
        })?;
        held = keys.begin_game_hold(u16::from(b'O'), process.hwnd.0 as usize)?;
        let token = held.ok_or("Camera recovery input was not accepted")?;
        while start.elapsed() < Duration::from_secs(3) {

            current()?;
            if process.target_foreground() != Some(true) {
                return Err("Camera recovery lost foreground".into());
            }
            if (distance()? - wanted).abs() <= 0.01 {
                return Ok(());
            }
            if !keys.renew_game_hold(token, process.hwnd.0 as usize)? {
                return Err("Camera recovery input lease expired".into());
            }
            std::thread::sleep(Duration::from_millis(1));

        }
        Err("The native camera did not return to its recorded distance".into())

    })();
    let input_cleanup = held.take().map_or(Ok(()), |token| keys.end_game_hold(token));
    let cleanup = patch.restore(&process, &current, |address, expected, original| {

        current()?;
        process.check_private_data(address, original.len(), true)?;
        if native::read(&process, address, expected.len())? != expected {
            return Err("An independent camera limit is preserved".into());
        }
        process.cleanup().write_bytes(address, original).map_err(|error| error.to_string())

    });
    state["trial_error"] = json!(trial.as_ref().err());
    state["input_cleanup_error"] = json!(input_cleanup.as_ref().err());
    state["cleanup_error"] = json!(cleanup.as_ref().err());
    state["limit_restored"] =
        json!(cleanup.is_ok() && native::read(&process, address, 4).ok().as_ref() == Some(&original));
    std::thread::sleep(Duration::from_millis(100));
    state["distance_after"] = json!(distance().ok());
    state["distance_restored"] = json!(distance().is_ok_and(|value| (value - wanted).abs() <= 0.01));
    state["duration_us"] = json!(start.elapsed().as_micros());
    fs::write(&output, serde_json::to_vec_pretty(&state).unwrap()).unwrap();
    let mut observed_pid = 0;
    unsafe {

        GetWindowThreadProcessId(previous, Some(&mut observed_pid));
        if GetForegroundWindow() == process.hwnd && observed_pid == previous_pid && previous_pid != 0 {
            let _ = SetForegroundWindow(previous);
        }

    }
    input_cleanup.unwrap();
    cleanup.unwrap();
    trial.unwrap();
    assert_eq!(state["limit_restored"], true);
    assert_eq!(state["distance_restored"], true);

}
