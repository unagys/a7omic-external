use super::*;
use std::collections::BTreeSet;
use std::mem::size_of;
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, VirtualQueryEx};

fn pointer(address: usize) -> bool {

    (0x10000..0x8000_0000_0000).contains(&address) && address.is_multiple_of(8)

}

fn word(bytes: &[u8], offset: usize) -> usize {

    usize::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())

}

fn relative_state(slot: usize, stored: [u8; 8]) -> usize {

    let base = slot as u32;
    let low = base.wrapping_sub(u32::from_le_bytes(stored[..4].try_into().unwrap()));
    let high = base.wrapping_sub(u32::from_le_bytes(stored[4..].try_into().unwrap()));
    ((u64::from(high) << 32) | u64::from(low)) as usize

}

fn state_shape(header: &[u8; 48]) -> Option<(usize, usize, usize)> {

    let (global, base, top) = (word(header, 24), word(header, 32), word(header, 40));
    if header[0] != 10
        || !pointer(global)
        || !pointer(base)
        || !pointer(top)
        || top < base
        || top - base > 4 * 1024 * 1024
        || !(top - base).is_multiple_of(16)
    {
        return None;
    }
    Some((global, base, top))

}

fn ref_kind(vtable: usize, module_base: usize) -> Option<&'static str> {

    match vtable.checked_sub(module_base)? {

        0x6b99d38 => Some("weak_thread_ref"),
        0x6dd7638 => Some("live_lua_ref_owner"),
        _ => None,

    }

}

fn pointer_fields(bytes: &[u8]) -> Vec<serde_json::Value> {

    assert!(bytes.len() <= 1024 && bytes.len().is_multiple_of(8));
    (0..bytes.len())
        .step_by(8)
        .filter_map(|offset| {

            let value = word(bytes, offset);
            pointer(value).then_some(json!({"offset":offset,"address":value}))

        })
        .collect()

}

fn private_span(reader: &Reader, address: usize, bytes: usize, queries: &mut usize) -> bool {

    reader.check().unwrap();
    if !pointer(address) || bytes == 0 || bytes > 4096 || *queries >= 512 {
        return false;
    }
    *queries += 1;
    let mut region = MEMORY_BASIC_INFORMATION::default();
    // safety: the owned query handle and initialized output remain live for the native call.
    let returned = unsafe {
        VirtualQueryEx(
            HANDLE(reader.handle.as_raw_handle()),
            Some(address as *const _),
            &mut region,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if returned != size_of::<MEMORY_BASIC_INFORMATION>()
        || region.State != MEM_COMMIT
        || region.Type != MEM_PRIVATE
        || ![2, 4, 8].contains(&region.Protect.0)
    {
        return false;
    }
    let start = region.BaseAddress as usize;
    start <= address
        && address
            .checked_add(bytes)
            .zip(start.checked_add(region.RegionSize))
            .is_some_and(|(end, region_end)| end <= region_end)

}

#[test]
fn state_hypotheses_reject_malformed_headers() {

    let mut header = [0; 48];
    header[0] = 10;
    for (offset, address) in [(24, 0x20000usize), (32, 0x30000), (40, 0x30020)] {
        header[offset..offset + 8].copy_from_slice(&address.to_le_bytes());
    }
    assert_eq!(state_shape(&header), Some((0x20000, 0x30000, 0x30020)));
    for (offset, value) in [(24, 0usize), (24, usize::MAX), (32, 0x30028), (40, 0x30008), (40, 0x900000)] {

        let mut bad = header;
        bad[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
        assert_eq!(state_shape(&bad), None);

    }
    header[0] = 7;
    assert_eq!(state_shape(&header), None);
    assert!(!pointer(0) && !pointer(usize::MAX) && !pointer(0x10001));
    let (slot, address) = (0x212340usize, 0x1234567890usize);
    let mut encoded = [0; 8];
    encoded[..4].copy_from_slice(&(slot as u32).wrapping_sub(address as u32).to_le_bytes());
    encoded[4..].copy_from_slice(&(slot as u32).wrapping_sub((address as u64 >> 32) as u32).to_le_bytes());
    assert_eq!(relative_state(slot, encoded), address);
    let image = 0x140000000;
    assert_eq!(ref_kind(image + 0x6b99d38, image), Some("weak_thread_ref"));
    assert_eq!(ref_kind(image + 0x6dd7638, image), Some("live_lua_ref_owner"));
    assert_eq!(ref_kind(image + 0x6b99d40, image), None);
    assert_eq!(ref_kind(0, image), None);

}

#[test]
#[ignore = "bounded read-only Cec3 ScriptContext hypotheses; not verified GC offsets or a writable binding"]
fn capture_script_context_states() {

    let directory = PathBuf::from(std::env::var_os("A7MC_SWORD_STATE_DIR").expect("Capture directory is required"));
    assert!(directory.is_absolute() && !directory.join("states.json").exists());
    let input: Input = serde_json::from_slice(&fs::read(directory.join("input.json")).unwrap()).unwrap();
    assert_eq!(input.place_id, 13772394625);
    assert_eq!(input.user_id, 8577118279);
    let hash = format!("{:x}", Sha256::digest(fs::read(&input.player).unwrap()));
    assert_eq!(hash, "11a30ada177d15a9ec1c1dc30957b28b46839c9c6407e53be6138d2f12f6f2fe");
    let version = capture_version(&hash).unwrap();
    assert_eq!(offsets::version_for_binary_sha256(&hash), Some(version));
    let _offsets = OffsetScope(offsets::active_index());
    offsets::activate_version(offsets::version_index(version).unwrap());
    // safety: the fresh query/read handle transfers ownership once and is closed on every exit.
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
    let mut pe = [0; 4096];
    reader.read_bytes(input.module_base, &mut pe).unwrap();
    assert_eq!(&pe[..2], b"MZ");
    let nt = u32::from_le_bytes(pe[60..64].try_into().unwrap()) as usize;
    assert!(nt < pe.len() - 84);
    assert_eq!(&pe[nt..nt + 4], b"PE\0\0");
    assert_eq!(u16::from_le_bytes(pe[nt + 4..nt + 6].try_into().unwrap()), 0x8664);
    assert_eq!(u32::from_le_bytes(pe[nt + 80..nt + 84].try_into().unwrap()) as usize, input.module_size);
    let fake: usize = read_value(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap();
    let model: usize = read_value(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap();
    let root = Instance::new(&reader, model);
    assert_eq!(root.class().unwrap(), "DataModel");
    assert_eq!(read_value::<u64>(&reader, model + offsets::data_model::place_id()).unwrap(), input.place_id);
    let services = root.children_complete(256).unwrap();
    let players = child(root, &services, "Players");
    let player: usize = read_value(&reader, players.address + offsets::player::local_player()).unwrap();
    assert_eq!(read_value::<u64>(&reader, player + offsets::player::user_id()).unwrap(), input.user_id);
    let contexts = services.iter().filter(|node| node.class().unwrap() == "ScriptContext").copied().collect::<Vec<_>>();
    assert_eq!(contexts.len(), 1, "Expected one ScriptContext service");
    let context = contexts[0];
    assert_eq!(context.parent().unwrap().map(|parent| parent.address), Some(model));
    let context_name = context.name().unwrap();
    assert_eq!(context.class().unwrap(), "ScriptContext");
    let mut queries = 0;
    let mut slots = [0; 0x500];
    assert!(private_span(&reader, context.address + 0x400, slots.len(), &mut queries));
    reader.read_bytes(context.address + 0x400, &mut slots).unwrap();
    let mut seen = BTreeSet::new();
    let mut candidates = Vec::new();
    let mut header_summaries = Vec::new();
    let mut reference_owners = Vec::new();
    let mut thread_states = Vec::new();
    let mut observed_globals = BTreeSet::new();
    let (mut readable_headers, mut thread_headers, mut global_headers, mut page_headers, mut read_errors) =
        (0, 0, 0, 0, 0);
    for (index, bytes) in slots.chunks_exact(8).enumerate() {

        let slot = context.address + 0x400 + index * 8;
        let encoded: [u8; 8] = bytes.try_into().unwrap();
        for (encoding, address) in [
            ("direct", usize::from_le_bytes(encoded)),
            ("legacy_relative32_hypothesis", relative_state(slot, encoded)),
        ] {

            if !seen.insert(address) || !private_span(&reader, address, 48, &mut queries) {
                continue;
            }
            let mut header = [0; 48];
            if reader.read_bytes(address, &mut header).is_err() {

                read_errors += 1;
                continue;

            }
            readable_headers += 1;
            if header_summaries.len() < 64 {

                let fields = pointer_fields(&header);
                let first = word(&header, 0);
                header_summaries.push(json!({"slot_offset":slot-context.address,"encoding":encoding,
                    "address":address,"tag_prefix":&header[..3],"pointer_fields":fields,
                    "first_word_in_target_image":(input.module_base..input.module_base+input.module_size)
                        .contains(&first)}));

            }
            if encoding == "direct"
                && let Some(kind) = ref_kind(word(&header, 0), input.module_base)
                && private_span(&reader, address, if kind == "live_lua_ref_owner" { 80 } else { 48 }, &mut queries)
            {

                let span = if kind == "live_lua_ref_owner" { 80 } else { 48 };
                let mut body = vec![0; span];
                reader.read_bytes(address, &mut body).unwrap();
                assert_eq!(word(&body, 0), word(&header, 0));
                let fields = pointer_fields(&body);
                let mut links = Vec::new();
                let mut linked = BTreeSet::new();
                for offset in (16..span).step_by(8) {

                    let target = word(&body, offset);
                    if target == address || !linked.insert(target) || !private_span(&reader, target, 48, &mut queries) {
                        continue;
                    }
                    let mut target_header = [0; 48];
                    if reader.read_bytes(target, &mut target_header).is_err() {

                        read_errors += 1;
                        continue;

                    }
                    links.push(json!({"offset":offset,"address":target,"tag_prefix":&target_header[..3],
                        "pointer_fields":pointer_fields(&target_header),
                        "state_layout_hypothesis":state_shape(&target_header),
                        "first_word_in_target_image":(input.module_base..input.module_base+input.module_size)
                            .contains(&word(&target_header, 0))}));
                    if kind == "live_lua_ref_owner"
                        && offset == 64
                        && let Some((global, base, top)) = state_shape(&target_header)
                    {

                        let mut state = json!({"owner_slot":slot-context.address,"owner":address,
                            "thread_offset":offset,"thread":target,"global":global,"base":base,"top":top,
                            "type_offset":0,"global_shape_matches":false,"object_extent_verified":false});
                        if observed_globals.insert(global) && private_span(&reader, global, 1024, &mut queries) {

                            let mut data = [0; 1024];
                            reader.read_bytes(global, &mut data).unwrap();
                            let fields = pointer_fields(&data);
                            state["global_pointer_fields"] = fields.into();
                            state["global_prefix_scalars"] = (0..32)
                                .step_by(8)
                                .filter_map(|field| {

                                    let value = word(&data, field);
                                    (value <= 4 * 1024 * 1024 * 1024usize)
                                        .then_some(json!({"offset":field,"value":value}))

                                })
                                .collect::<Vec<_>>()
                                .into();
                            let mut pages = Vec::new();
                            let mut visited = BTreeSet::new();
                            for field in (0..data.len()).step_by(8) {

                                let candidate = word(&data, field);
                                if pages.len() >= 96
                                    || !visited.insert(candidate)
                                    || !private_span(&reader, candidate, 64, &mut queries)
                                {
                                    continue;
                                }
                                let mut page_data = [0; 64];
                                reader.read_bytes(candidate, &mut page_data).unwrap();
                                let size = i32::from_le_bytes(page_data[32..36].try_into().unwrap());
                                let block = i32::from_le_bytes(page_data[36..40].try_into().unwrap());
                                if (128..=65536).contains(&size) && block >= 24 && block <= size - 64 {
                                    pages.push(json!({"global_offset":field,"address":candidate,
                                        "size":size,"block":block,"pointer_fields":pointer_fields(&page_data),
                                        "page_layout_verified":false}));
                                }

                            }
                            state["page_header_candidates"] = pages.into();
                            let (total, page, gc_state) = (word(&data, 88), word(&data, 792), data[73]);
                            state["total_bytes_hypothesis"] = total.into();
                            state["page_hypothesis"] = page.into();
                            state["gc_state_hypothesis"] = gc_state.into();
                            if gc_state <= 8
                                && (1024..=4 * 1024 * 1024 * 1024usize).contains(&total)
                                && private_span(&reader, page, 64, &mut queries)
                            {

                                let mut page_data = [0; 64];
                                reader.read_bytes(page, &mut page_data).unwrap();
                                let size = i32::from_le_bytes(page_data[32..36].try_into().unwrap());
                                let block = i32::from_le_bytes(page_data[36..40].try_into().unwrap());
                                state["page_size_hypothesis"] = size.into();
                                state["block_size_hypothesis"] = block.into();
                                state["global_shape_matches"] =
                                    ((128..=65536).contains(&size) && block >= 24 && block <= size - 64).into();

                            }

                        }
                        thread_states.push(state);

                    }

                }
                let mut current_body = vec![0; span];
                reader.read_bytes(address, &mut current_body).unwrap();
                assert_eq!(word(&current_body, 0), word(&body, 0));
                for link in &links {
                    assert_eq!(word(&current_body, link["offset"].as_u64().unwrap() as usize),
                        link["address"].as_u64().unwrap() as usize);
                }
                let mut current_slot = [0; 8];
                reader.read_bytes(slot, &mut current_slot).unwrap();
                assert_eq!(current_slot, encoded);
                reference_owners.push(json!({"slot_offset":slot-context.address,"address":address,
                    "kind":kind,"vtable_rva":word(&body,0)-input.module_base,"pointer_fields":fields,
                    "links":links,"observed_span":span,"object_extent_verified":false}));
                assert!(reference_owners.len() <= 8, "Typed reference owner bound exceeded");

            }
            let Some((global, base, top)) = state_shape(&header) else {
                continue;
            };
            thread_headers += 1;
            if !private_span(&reader, global, 1024, &mut queries) {
                continue;
            }
            let mut global_header = [0; 1024];
            if reader.read_bytes(global, &mut global_header).is_err() {

                read_errors += 1;
                continue;

            }
            global_headers += 1;
            let total_bytes = word(&global_header, 88);
            let page = word(&global_header, 792);
            if global_header[73] > 8
                || !(1024..=4 * 1024 * 1024 * 1024usize).contains(&total_bytes)
                || !private_span(&reader, page, 64, &mut queries)
            {
                continue;
            }
            let mut page_header = [0; 64];
            if reader.read_bytes(page, &mut page_header).is_err() {

                read_errors += 1;
                continue;

            }
            page_headers += 1;
            let size = i32::from_le_bytes(page_header[32..36].try_into().unwrap());
            let block = i32::from_le_bytes(page_header[36..40].try_into().unwrap());
            if !(128..=65536).contains(&size) || block < 24 || block > size - 64 {
                continue;
            }
            let next = word(&page_header, 8);
            if next != 0 && !pointer(next) {
                continue;
            }
            let mut now = [0; 8];
            reader.read_bytes(slot, &mut now).unwrap();
            if now != encoded {
                continue;
            }
            let mut current_header = [0; 48];
            reader.read_bytes(address, &mut current_header).unwrap();
            if state_shape(&current_header).is_none_or(|state| state.0 != global) {
                continue;
            }
            candidates.push(json!({"slot_offset":slot-context.address,"encoding":encoding,"address":address,
                "global":global,"base":base,"top":top,"total_bytes":total_bytes,"page":page,
                "page_size":size,"block_size":block,"gc_state":global_header[73]}));
            assert!(candidates.len() <= 4, "State hypothesis match bound exceeded");

        }

    }

    assert_eq!(read_value::<usize>(&reader, input.module_base + offsets::fake_data_model::pointer()).unwrap(), fake);
    assert_eq!(read_value::<usize>(&reader, fake + offsets::fake_data_model::real_data_model()).unwrap(), model);
    assert_eq!(read_value::<usize>(&reader, players.address + offsets::player::local_player()).unwrap(), player);
    assert_eq!(read_value::<u64>(&reader, player + offsets::player::user_id()).unwrap(), input.user_id);
    assert_eq!(read_value::<u64>(&reader, model + offsets::data_model::place_id()).unwrap(), input.place_id);
    assert_eq!(context.parent().unwrap().map(|parent|parent.address), Some(model));
    assert_eq!(context.name().unwrap(), context_name);
    assert_eq!(context.class().unwrap(), "ScriptContext");
    reader.check().unwrap();
    let report = json!({"pid":input.pid,"creation":input.creation,"binary_sha256":hash,"offset_version":version,
        "user_id":input.user_id,"place_id":input.place_id,"data_model":model,"script_context":context.address,
        "script_context_name":context_name,
        "scope":"160 aligned ScriptContext slots, typed Lua-reference owners and one data-pointer hop; no GC traversal",
        "reads":reader.reads.load(Ordering::Relaxed),"bytes":reader.bytes.load(Ordering::Relaxed),
        "region_queries":queries,"candidates":candidates,"hypotheses_verified":false,"atomic_snapshot":false,
        "readable_headers":readable_headers,"thread_shape_headers":thread_headers,
        "global_headers":global_headers,"page_headers":page_headers,"read_errors":read_errors,
        "header_summaries":header_summaries,"header_summaries_truncated":readable_headers>64,
        "reference_owners":reference_owners,
        "thread_states":thread_states,
        "process_writes":0,"engine_calls":0,"script_execution":0,"gc_offsets_changed":false,
        "native_render_verified":false,"full_skin_verified":false});
    save(&directory, "states.json", &serde_json::to_vec_pretty(&report).unwrap());
    println!("{report}");

}
