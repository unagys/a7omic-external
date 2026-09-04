use std::sync::Mutex;

use crate::process::ProcessError;
use crate::offsets::mesh_content_provider as fields;

use super::*;

const __BASE: usize = 0x1_0000_0000;
const __PROVIDER: usize = __BASE + 0x11000;
const __CACHE: usize = __BASE + 0x13000;
const __HEAD: usize = __BASE + 0x14000;
const __NODE: usize = __BASE + 0x14100;
const __ITEM: usize = __BASE + 0x15000;
const __MESH: usize = __BASE + 0x16000;
const __VERTICES: usize = __BASE + 0x17000;
const __FACES: usize = __BASE + 0x18000;
const __ID: u64 = 71398207572334;

struct Memory {
    bytes: Mutex<Vec<u8>>,
    mutate: Mutex<Option<(usize, usize, usize)>>,
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let mut bytes = self.bytes.lock().unwrap();
        let offset = address.checked_sub(__BASE).unwrap_or(usize::MAX);
        let source = bytes.get(offset..offset.saturating_add(buffer.len()))
            .ok_or(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() })?;
        buffer.copy_from_slice(source);
        let mut mutate = self.mutate.lock().unwrap();
        if let Some((trigger, field, value)) = *mutate
            && address == trigger
        {
            bytes[field - __BASE..field - __BASE + 8].copy_from_slice(&value.to_le_bytes());
            *mutate = None;
        }
        Ok(())

    }
}

impl Memory {
    fn put(&self, address: usize, value: &[u8]) {

        self.bytes.lock().unwrap()[address - __BASE..address - __BASE + value.len()]
            .copy_from_slice(value);

    }

    fn pointer(&self, address: usize, value: usize) {

        self.put(address, &value.to_le_bytes());

    }

    fn text(&self, address: usize, text: &str) {

        let data = __BASE + 0x19000;
        self.pointer(address, data);
        self.pointer(address + 16, text.len());
        self.pointer(address + 24, text.len().max(16));
        self.put(data, text.as_bytes());

    }

    fn rtti(&self, object: usize, index: usize, name: &str) {

        let table = __BASE + 0x100 + index * 0x100;
        let locator = __BASE + 0x600 + index * 0x40;
        let descriptor = __BASE + 0x1000 + index * 0x1000;
        self.pointer(object, table);
        self.pointer(table - 8, locator);
        self.put(locator, &1_u32.to_le_bytes());
        self.put(locator + 12, &((descriptor - __BASE) as u32).to_le_bytes());
        self.put(locator + 20, &((locator - __BASE) as u32).to_le_bytes());
        self.put(descriptor + 16, name.as_bytes());
        self.put(descriptor + 16 + name.len(), &[0]);

    }
}

fn fixture() -> (Memory, Root, Range<usize>) {

    let memory = Memory { bytes: Mutex::new(vec![0; 0x20000]), mutate: Mutex::new(None) };
    memory.rtti(__PROVIDER, 0, ".?AVMeshContentProvider@RBX@@");
    let cache_type = format!(".?AV?$MemEnforcedLRUCache@{}CachedItem@CacheableContentProvider@RBX@@", "x".repeat(256));
    memory.rtti(__CACHE, 1, &cache_type);
    memory.rtti(__ITEM, 2, ".?AV?$_Ref_count_obj_alloc3@VCachedItem@CacheableContentProvider@RBX@@");
    memory.rtti(__MESH, 3, ".?AV?$_Ref_count_obj_alloc3@UFileMeshData@RBX@@");
    for (field, value) in [
        (__CACHE + fields::HEAD, __HEAD), (__CACHE + fields::COUNT, 1),
        (__HEAD, __NODE), (__HEAD + 8, __NODE),
        (__NODE, __HEAD), (__NODE + 8, __HEAD),
        (__NODE + fields::CACHED_ITEM, __ITEM + 0x18), (__NODE + fields::CACHED_ITEM_REF, __ITEM),
        (__ITEM + fields::MESH_DATA, __MESH + 0x18), (__ITEM + fields::MESH_DATA_REF, __MESH),
        (__MESH + 0x18, __VERTICES), (__MESH + 0x20, __VERTICES + 120),
        (__MESH + 0x28, __VERTICES + 120),
        (__MESH + 0x48, __FACES), (__MESH + 0x50, __FACES + 12),
        (__MESH + 0x58, __FACES + 12),
    ] {
        memory.pointer(field, value);
    }
    memory.text(__NODE + 16, &format!("https://assetdelivery.roblox.com/v1/asset/?id={__ID}"));
    for (index, point) in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        .into_iter().enumerate()
    {
        for (axis, value) in point.into_iter().enumerate() {
            memory.put(__VERTICES + index * 40 + axis * 4, &value.to_le_bytes());
        }
        memory.put(__FACES + index * 4, &(index as u32).to_le_bytes());
    }
    (memory, Root { cache: __CACHE, provider: __PROVIDER }, __BASE..__BASE + 0x10000)

}

#[test]
fn reads_exact_asset_from_typed_provider_lru_with_long_rtti() {

    let (memory, root, image) = fixture();
    let mesh = load(&memory, root, __ID, &image).unwrap();
    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(&*mesh.indices, &[0, 1, 2]);

}

#[test]
fn rejects_other_asset_ids_and_similar_query_names() {

    let (memory, root, image) = fixture();
    assert!(load(&memory, root, __ID / 10, &image).is_err());
    memory.text(__NODE + 16, &format!("https://assetdelivery.roblox.com/v1/asset/?otherid={__ID}"));
    assert!(load(&memory, root, __ID, &image).is_err());

}

#[test]
fn rejects_invalid_cache_type_and_provider_replacement() {

    let (memory, root, image) = fixture();
    memory.rtti(__CACHE, 1, ".?AVAsyncHttpQueue@RBX@@");
    assert!(load(&memory, root, __ID, &image).is_err());
    let (memory, root, image) = fixture();
    memory.pointer(__PROVIDER, 0);
    assert!(load(&memory, root, __ID, &image).is_err());

}

#[test]
fn rejects_malformed_and_non_circular_cache_lists() {

    for (field, value) in [(__CACHE + fields::COUNT, 8193), (__NODE, __NODE), (__NODE + 8, 0), (__HEAD + 8, 0)] {
        let (memory, root, image) = fixture();
        memory.pointer(field, value);
        assert!(load(&memory, root, __ID, &image).is_err());
    }

}

#[test]
fn rejects_changed_mesh_identity_and_spans_during_copy() {

    for (field, value) in [
        (__NODE + fields::CACHED_ITEM, __ITEM + 0x20), (__ITEM + fields::MESH_DATA, __MESH + 0x20),
        (__MESH + 0x20, __VERTICES + 80), (__CACHE + fields::HEAD, __HEAD + 8),
        (__PROVIDER, 0),
    ] {
        let (memory, root, image) = fixture();
        *memory.mutate.lock().unwrap() = Some((__VERTICES, field, value));
        assert!(load(&memory, root, __ID, &image).is_err());
    }

}

#[test]
fn rejects_non_finite_vertices_and_out_of_range_indices() {

    let (memory, root, image) = fixture();
    memory.put(__VERTICES, &f32::NAN.to_le_bytes());
    assert!(load(&memory, root, __ID, &image).is_err());
    let (memory, root, image) = fixture();
    memory.put(__FACES, &3_u32.to_le_bytes());
    assert!(load(&memory, root, __ID, &image).is_err());

}

#[test]
fn rejects_overflowing_cache_pointer_offsets() {

    let (memory, _, _) = fixture();
    assert_eq!(ptr(&memory, usize::MAX, 1), None);
    assert_eq!(ptr(&memory, __CACHE, 8), Some(__HEAD));

}

#[test]
fn rejects_duplicate_asset_entries_and_empty_caches() {

    let (memory, root, image) = fixture();
    let duplicate = __NODE + 0x100;
    for (field, value) in [
        (__CACHE + fields::COUNT, 2), (__HEAD + 8, duplicate), (__NODE, duplicate),
        (duplicate, __HEAD), (duplicate + 8, __NODE),
        (duplicate + 0x38, __ITEM + 0x18), (duplicate + 0x40, __ITEM),
    ] { memory.pointer(field, value); }
    memory.text(duplicate + 16, &format!("https://assetdelivery.roblox.com/v1/asset/?id={__ID}"));
    assert!(load(&memory, root, __ID, &image).is_err());
    memory.pointer(__CACHE + fields::COUNT, 0);
    memory.pointer(__HEAD, __HEAD);
    memory.pointer(__HEAD + 8, __HEAD);
    assert!(load(&memory, root, __ID, &image).is_err());

}

#[test]
fn rejects_rtti_from_a_different_module() {

    let (memory, root, image) = fixture();
    let locator = __BASE + 0x640;
    memory.put(locator + 20, &0_u32.to_le_bytes());
    assert!(load(&memory, root, __ID, &image).is_err());

}

#[test]
fn reads_asset_id_uri_without_accepting_a_prefix_match() {

    let (memory, root, image) = fixture();
    memory.text(__NODE + 16, &format!("rbxassetid://{__ID}"));
    assert!(load(&memory, root, __ID, &image).is_ok());
    assert!(load(&memory, root, __ID / 10, &image).is_err());

}

#[test]
fn locates_the_current_cache_vtable_from_module_rtti() {

    let (memory, _, image) = fixture();
    let tables = cache_vtables(&memory, &image, std::slice::from_ref(&image));
    assert_eq!(tables, vec![__BASE + 0x200]);
    assert_eq!(
        scan(&memory, &[__CACHE..__CACHE + 0x100], &tables[0].to_le_bytes(), 8),
        vec![__CACHE],
    );

}

#[test]
#[ignore = "requires a verified live target and an explicit A7OMIC_LIVE_MESH_ID"]
fn live_resident_mesh_lru() {

    let id: u64 = std::env::var("A7OMIC_LIVE_MESH_ID")
        .expect("set A7OMIC_LIVE_MESH_ID to an observed resident asset ID").parse().unwrap();
    let auth = crate::auth::AuthControl::default();
    let process = crate::process::TargetProcess::attach(crate::auth_services::AuthService::new(auth)).unwrap();
    let fake: usize = process.read(process.module_base + crate::offsets::fake_data_model::POINTER).unwrap();
    let data_model: usize = process.read(fake + crate::offsets::fake_data_model::REAL_DATA_MODEL).unwrap();
    let image = process.module_base..process.module_base.checked_add(process.module_size).unwrap();
    let image_regions = process.readable_regions(image.clone(), false).into_iter()
        .map(|region| region.base..region.base + region.size).collect::<Vec<_>>();
    let private_regions = process.readable_regions(0x1_0000..0x8000_0000_0000, true).into_iter()
        .map(|region| region.base..region.base + region.size).collect::<Vec<_>>();
    let caches = discover(&process, data_model, &image, &image_regions, &private_regions);
    let mesh = caches.into_iter().find_map(|cache| load(&process, cache, id, &image).ok())
        .expect("exact resident mesh did not decode");
    eprintln!("resident_mesh_lru: pid={} version={} asset_id={} vertices={} triangles={}",
        process.pid, process.version, id, mesh.vertices.len(), mesh.indices.len() / 3);
    assert!(mesh.vertices.len() > 2 && mesh.indices.len() >= 3);

}
