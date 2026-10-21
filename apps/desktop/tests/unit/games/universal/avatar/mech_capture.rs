use super::*;
use crate::services::luau_decompiler;
use std::time::Duration;

#[test]
#[ignore = "explicit identity-pinned read-only ability source capture; no script execution"]
fn capture_current_ability_source() {

    let directory = PathBuf::from(std::env::var_os("A7MC_AVATAR_SOURCE_DIR").expect("Capture directory is required"));
    assert!(directory.is_absolute());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap())), executable_sha256);
    offsets::activate_version(offsets::version_index("version-cec3ad5889b447cf").unwrap());
    // safety: the read/query handle is transferred once into an owned handle.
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
    assert_eq!(node(&reader, model).unwrap().class, "DataModel");
    assert_eq!(pointer(&reader, model + offsets::data_model::place_id()).unwrap() as u64, input.place_id);
    let seed: Value = serde_json::from_slice(&fs::read(directory.join("seed.json")).unwrap()).unwrap();
    assert_eq!(seed["pid"], input.pid);
    assert_eq!(seed["creation"], input.creation);
    let player = seed["player"].as_u64().unwrap() as usize;
    let player_node = node(&reader, player).unwrap();
    assert_eq!(player_node.class, "Player");
    let players = node(&reader, player_node.parent).unwrap();
    assert_eq!(players.class, "Players");
    assert_eq!(players.parent, model);
    assert_eq!(pointer(&reader, players.address + offsets::player::local_player()).unwrap(), player);
    let storage = node(&reader, seed["storage"].as_u64().unwrap() as usize).unwrap();
    assert_eq!(storage.class, "ReplicatedStorage");
    assert_eq!(storage.parent, model);
    assert_eq!(pointer(&reader, player + offsets::player::user_id()).unwrap() as u64, input.user_id);
    let character = node(&reader, pointer(&reader, player + offsets::player::model_instance()).unwrap()).unwrap();
    assert_eq!(character.class, "Model");
    let scope = seed["scope"].as_str().unwrap_or("ability_controller");
    let mut core_path = Vec::new();
    if scope == "core_pool" {

        let ancestry = seed["core_path"].as_array().unwrap();
        assert_eq!(ancestry.len(), 4);
        let mut parent = model;
        for (record, (name, kind)) in ancestry.iter().zip([
            ("CoreGui", "CoreGui"),
            ("RobloxGui", "ScreenGui"),
            ("Modules", "Folder"),
            ("InspectAndBuy", "Folder"),
        ]) {

            let item = node(&reader, record["address"].as_u64().unwrap() as usize).unwrap();
            assert_eq!(item.name, name);
            assert_eq!(item.class, kind);
            assert_eq!(item.parent, parent);
            parent = item.address;
            core_path.push(item);

        }

    }
    let shared = if scope == "ability_definition" {

        let shared = node(&reader, seed["shared"].as_u64().unwrap() as usize).unwrap();
        assert_eq!(shared.name, "Shared");
        assert_eq!(shared.class, "Folder");
        assert_eq!(shared.parent, storage.address);
        Some(shared)

    } else {
        None
    };
    let (parent_name, expected_name, expected_class, parent_address) = match scope {

        "ability_controller" => ("Controllers", "AbilityController", "ModuleScript", storage.address),
        "ability_utils" => ("Shared", "AbilityUtils", "ModuleScript", storage.address),
        "character_ability" | "character_ability_source" => {
            ("Abilities", seed["name"].as_str().unwrap(), "LocalScript", character.address)
        }
        "ability_definition" => ("Abilities", "Doppelganger", "ModuleScript", shared.as_ref().unwrap().address),
        "core_pool" => ("InspectAndBuy", "CharacterModelPool", "ModuleScript", core_path[2].address),
        _ => panic!("Unsupported source capture scope"),

    };
    let controllers = node(&reader, seed["controllers"].as_u64().unwrap() as usize).unwrap();
    assert_eq!(controllers.class, if scope == "ability_definition" { "ModuleScript" } else { "Folder" });
    assert_eq!(controllers.name, parent_name);
    assert_eq!(controllers.parent, parent_address);
    let target = node(&reader, seed["script"].as_u64().unwrap() as usize).unwrap();
    assert_eq!(target.class, expected_class);
    assert_eq!(target.name, expected_name);
    assert_eq!(target.parent, controllers.address);
    let mut scene = Scene {
        character: character.address,
        head: 0,
        fences: BTreeMap::new(),
        inputs: Transaction::default(),
        flags: Vec::new(),
    };
    for owner in [&player_node, &players, &storage, &controllers, &target, &character] {
        scene.owner(&reader, owner).unwrap();
    }
    if let Some(shared) = &shared {
        scene.owner(&reader, shared).unwrap();
    }
    for owner in core_path.iter().take(3) {
        scene.owner(&reader, owner).unwrap();
    }
    for address in [
        input.module_base + offsets::fake_data_model::pointer(),
        fake + offsets::fake_data_model::real_data_model(),
        model + offsets::data_model::place_id(),
        players.address + offsets::player::local_player(),
        player + offsets::player::user_id(),
        player + offsets::player::model_instance(),
    ] {
        scene.fence(&reader, address).unwrap();
    }
    let script = luau_decompiler::require_script(&reader, model, target.address).unwrap();
    let mut source_errors = BTreeMap::new();
    let mut candidates = if scope == "character_ability_source" {

        let proof: Value = serde_json::from_slice(&fs::read(directory.join("source_proof.json")).unwrap()).unwrap();
        assert_eq!(proof["pid"], input.pid);
        assert_eq!(proof["creation"], input.creation);
        assert_eq!(proof["binary_sha256"], executable_sha256);
        assert_eq!(proof["candidate_source_field_offset"], 0x178);
        assert_eq!(proof["sha256"], "c8c053757562c4cbaa13227716efca694e0bbadb4089a7fcaf01f9ef4283bd65");
        let schema: Value = serde_json::from_slice(&fs::read(directory.join("source_schema.json")).unwrap()).unwrap();
        assert_eq!(schema["pid"], input.pid);
        assert_eq!(schema["creation"], input.creation);
        assert_eq!(schema["binary_sha256"], executable_sha256);
        assert_eq!(schema["class_descriptor"].as_u64().unwrap() as usize,
            pointer(&reader, target.address + offsets::instance::class_descriptor()).unwrap());
        let source = schema["properties"].as_array().unwrap().iter().find(|item| item["name"] == "Source").unwrap();
        assert_eq!(source["owner"], "Script");
        let accessor = source["accessor"].as_u64().unwrap() as usize;
        assert_eq!(pointer(&reader, source["descriptor"].as_u64().unwrap() as usize + 0x98).unwrap(), accessor);
        scene.fence(&reader, source["descriptor"].as_u64().unwrap() as usize + 0x98).unwrap();
        scene.fence(&reader, accessor).unwrap();
        scene.fence(&reader, accessor + 8).unwrap();
        let methods = source["methods"].as_array().unwrap();
        assert_eq!(methods.len(), 2);
        assert_eq!(methods[0]["role"], "getter");
        assert_eq!(methods[1]["role"], "getter_adapter");
        let vtable = pointer(&reader, accessor).unwrap();
        scene.fence(&reader, vtable + 24).unwrap();
        assert_eq!(pointer(&reader, vtable + 24).unwrap(), methods[1]["address"].as_u64().unwrap() as usize);
        for (method, expected_hash) in methods.iter().zip([
            "1c49bc206d94dc7ea5361d2963aa645891c72078f13efd65b815e3337d7f75d6",
            "c07b4f6d8e8cddeb7ea67f8e6fd8a10e0ce643ef5d2014d21bbc9a4ae586affa",
        ]) {

            let address = method["address"].as_u64().unwrap() as usize;
            let size = usize::try_from(method["bytes"].as_u64().unwrap()).unwrap();
            assert!(size <= 512);
            let mut bytes = vec![0; size];
            reader.read_bytes(address, &mut bytes).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(&bytes)), expected_hash);

        }
        assert_eq!(pointer(&reader, accessor + 8).unwrap(), source["methods"][0]["address"].as_u64().unwrap() as usize);
        let code_address = proof["address"].as_u64().unwrap() as usize;
        let mut code = vec![0; 512];
        reader.read_bytes(code_address, &mut code).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&code)), proof["sha256"]);
        let mut found = Vec::new();
        for offset in [0x178, 0x180] {

            scene.fence(&reader, script.address + offset).unwrap();
            match luau_decompiler::read_candidate(&reader, &script, offset) {

                Ok(bytecode) => {

                    let confirmed = luau_decompiler::read_candidate(&reader, &script, offset).unwrap();
                    assert_eq!(bytecode.compressed_bytes, confirmed.compressed_bytes);
                    assert_eq!(Sha256::digest(&bytecode.bytes), Sha256::digest(&confirmed.bytes));
                    found.push((offset, bytecode));

                }
                Err(error) => {
                    source_errors.insert(offset, error);
                }

            }

        }
        found

    } else {
        luau_decompiler::probe(&reader, &script, None)
    };
    let mut captured = json!({"script":script.dto(),"candidate_count":candidates.len(),"script_execution":0});
    if scope == "character_ability_source" {

        captured["native_source_member_errors"] = serde_json::to_value(source_errors).unwrap();
        captured["source_layout"] = "two retained members derived from typed getter and native copy".into();

    }
    let mut artifacts = Vec::new();
    if candidates.len() == 1 {

        let (offset, bytecode) = candidates.pop().unwrap();
        captured["candidate_offset"] = offset.into();
        captured["bytecode_sha256"] = format!("{:x}", Sha256::digest(&bytecode.bytes)).into();
        captured["bytecode_bytes"] = bytecode.bytes.len().into();
        captured["compressed_bytes"] = bytecode.compressed_bytes.into();
        artifacts.push(("ability.bytecode", bytecode.bytes.clone()));
        match luau_decompiler::decompile(bytecode.bytes, Duration::from_secs(20)) {

            Ok(source) if source.len() <= 1024 * 1024 => {

                captured["source_sha256"] = format!("{:x}", Sha256::digest(source.as_bytes())).into();
                captured["source_file"] = "ability.luau".into();
                artifacts.push(("ability.luau", source.into_bytes()));

            }
            Ok(_) => captured["source_error"] = "Decoded source exceeded the capture bound".into(),
            Err(error) => captured["source_error"] = error.into(),

        }

    }
    scene.check(&reader).unwrap();
    reader.check().unwrap();
    assert_eq!(luau_decompiler::require_script(&reader, model, target.address).unwrap().path, script.path);
    use std::io::Write;
    for (name, bytes) in artifacts {
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(directory.join(name))
            .unwrap()
            .write_all(&bytes)
            .unwrap();
    }
    let report = json!({"pid":input.pid,"creation":input.creation,"binary_sha256":executable_sha256,
        "character":identity(&character),"capture":captured,"reads":reader.reads.load(Ordering::Relaxed),
        "bytes":reader.bytes.load(Ordering::Relaxed),"process_writes":0,"engine_calls":0,"script_execution":0,
        "ownership_checked":true,"atomic_snapshot":false,"producer_verified":false,"full_avatar_verified":false});
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(directory.join("report.json"))
        .unwrap()
        .write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    assert_eq!(report["capture"]["candidate_count"], 1, "No unique validated source; see report.json");
    assert!(report["capture"].get("source_error").is_none(), "Source decode incomplete; see report.json");

}
