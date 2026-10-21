use std::sync::Mutex;

use crate::offsets::mesh_content_provider as fields;
use crate::process::ProcessError;

use super::*;

const __base: usize = 0x1_0000_0000;
const __provider: usize = __base + 0x11000;
const __cache: usize = __base + 0x13000;
const __head: usize = __base + 0x14000;
const __node: usize = __base + 0x14100;
const __item: usize = __base + 0x15000;
const __mesh: usize = __base + 0x16000;
const __vertices: usize = __base + 0x17000;
const __faces: usize = __base + 0x18000;
const __id: u64 = 71398207572334;

struct Memory {
    bytes: Mutex<Vec<u8>>,
    mutate: Mutex<Option<(usize, usize, usize)>>,
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let mut bytes = self.bytes.lock().unwrap();
        let offset = address.checked_sub(__base).unwrap_or(usize::MAX);
        let source = bytes.get(offset..offset.saturating_add(buffer.len())).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: buffer.len(),
        })?;
        buffer.copy_from_slice(source);
        let mut mutate = self.mutate.lock().unwrap();
        if let Some((trigger, field, value)) = *mutate
            && address == trigger
        {

            bytes[field - __base..field - __base + 8].copy_from_slice(&value.to_le_bytes());
            *mutate = None;

        }
        Ok(())

    }
}

impl Memory {
    fn put(&self, address: usize, value: &[u8]) {

        self.bytes.lock().unwrap()[address - __base..address - __base + value.len()].copy_from_slice(value);

    }

    fn pointer(&self, address: usize, value: usize) {

        self.put(address, &value.to_le_bytes());

    }

    fn text(&self, address: usize, text: &str) {

        let data = __base + 0x19000;
        self.pointer(address, data);
        self.pointer(address + 16, text.len());
        self.pointer(address + 24, text.len().max(16));
        self.put(data, text.as_bytes());

    }

    fn rtti(&self, object: usize, index: usize, name: &str) {

        let table = __base + 0x100 + index * 0x100;
        let locator = __base + 0x600 + index * 0x40;
        let descriptor = __base + 0x1000 + index * 0x1000;
        self.pointer(object, table);
        self.pointer(table - 8, locator);
        self.put(locator, &1_u32.to_le_bytes());
        self.put(locator + 12, &((descriptor - __base) as u32).to_le_bytes());
        self.put(locator + 20, &((locator - __base) as u32).to_le_bytes());
        self.put(descriptor + 16, name.as_bytes());
        self.put(descriptor + 16 + name.len(), &[0]);

    }
}

fn fixture() -> (Memory, Root, Range<usize>) {

    let memory = Memory {
        bytes: Mutex::new(vec![0; 0x20000]),
        mutate: Mutex::new(None),
    };
    memory.rtti(__provider, 0, ".?AVMeshContentProvider@RBX@@");
    let cache_type = format!(
        ".?AV?$MemEnforcedLRUCache@{}CachedItem@CacheableContentProvider@RBX@@",
        "x".repeat(256)
    );
    memory.rtti(__cache, 1, &cache_type);
    memory.rtti(__item, 2, ".?AV?$_Ref_count_obj_alloc3@VCachedItem@CacheableContentProvider@RBX@@");
    memory.rtti(__mesh, 3, ".?AV?$_Ref_count_obj_alloc3@UFileMeshData@RBX@@");
    for (field, value) in [
        (__cache + fields::__head, __head),
        (__cache + fields::__count, 1),
        (__head, __node),
        (__head + 8, __node),
        (__node, __head),
        (__node + 8, __head),
        (__node + fields::__cached_item, __item + 0x18),
        (__node + fields::__cached_item_ref, __item),
        (__item + fields::__mesh_data, __mesh + 0x18),
        (__item + fields::__mesh_data_ref, __mesh),
        (__mesh + 0x18, __vertices),
        (__mesh + 0x20, __vertices + 120),
        (__mesh + 0x28, __vertices + 120),
        (__mesh + 0x48, __faces),
        (__mesh + 0x50, __faces + 12),
        (__mesh + 0x58, __faces + 12),
    ] {
        memory.pointer(field, value);
    }
    memory.text(__node + 16, &format!("https://assetdelivery.roblox.com/v1/asset/?id={__id}"));
    for (index, point) in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].into_iter().enumerate() {

        for (axis, value) in point.into_iter().enumerate() {
            memory.put(__vertices + index * 40 + axis * 4, &value.to_le_bytes());
        }
        memory.put(__faces + index * 4, &(index as u32).to_le_bytes());

    }
    (memory, Root { cache: __cache, provider: __provider }, __base..__base + 0x10000)

}

#[test]
fn reads_exact_asset_from_typed_provider_lru_with_long_rtti() {

    let (memory, root, image) = fixture();
    let mesh = load(&memory, root, __id, &image).unwrap();
    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(&*mesh.indices, &[0, 1, 2]);

}

#[test]
fn rejects_other_asset_ids_and_similar_query_names() {

    let (memory, root, image) = fixture();
    assert!(load(&memory, root, __id / 10, &image).is_err());
    memory.text(__node + 16, &format!("https://assetdelivery.roblox.com/v1/asset/?otherid={__id}"));
    assert!(load(&memory, root, __id, &image).is_err());

}

#[test]
fn rejects_invalid_cache_type_and_provider_replacement() {

    let (memory, root, image) = fixture();
    memory.rtti(__cache, 1, ".?AVAsyncHttpQueue@RBX@@");
    assert!(load(&memory, root, __id, &image).is_err());
    let (memory, root, image) = fixture();
    memory.pointer(__provider, 0);
    assert!(load(&memory, root, __id, &image).is_err());

}

#[test]
fn rejects_malformed_and_non_circular_cache_lists() {

    for (field, value) in [
        (__cache + fields::__count, 8193),
        (__node, __node),
        (__node + 8, 0),
        (__head + 8, 0),
    ] {

        let (memory, root, image) = fixture();
        memory.pointer(field, value);
        assert!(load(&memory, root, __id, &image).is_err());

    }

}

#[test]
fn rejects_changed_mesh_identity_and_spans_during_copy() {

    for (field, value) in [
        (__node + fields::__cached_item, __item + 0x20),
        (__item + fields::__mesh_data, __mesh + 0x20),
        (__mesh + 0x20, __vertices + 80),
        (__cache + fields::__head, __head + 8),
        (__provider, 0),
    ] {

        let (memory, root, image) = fixture();
        *memory.mutate.lock().unwrap() = Some((__vertices, field, value));
        assert!(load(&memory, root, __id, &image).is_err());

    }

}

#[test]
fn rejects_non_finite_vertices_and_out_of_range_indices() {

    let (memory, root, image) = fixture();
    memory.put(__vertices, &f32::NAN.to_le_bytes());
    assert!(load(&memory, root, __id, &image).is_err());
    let (memory, root, image) = fixture();
    memory.put(__faces, &3_u32.to_le_bytes());
    assert!(load(&memory, root, __id, &image).is_err());

}

#[test]
fn rejects_overflowing_cache_pointer_offsets() {

    let (memory, _, _) = fixture();
    assert_eq!(ptr(&memory, usize::MAX, 1), None);
    assert_eq!(ptr(&memory, __cache, 8), Some(__head));

}

#[test]
fn rejects_duplicate_asset_entries_and_empty_caches() {

    let (memory, root, image) = fixture();
    let duplicate = __node + 0x100;
    for (field, value) in [
        (__cache + fields::__count, 2),
        (__head + 8, duplicate),
        (__node, duplicate),
        (duplicate, __head),
        (duplicate + 8, __node),
        (duplicate + 0x38, __item + 0x18),
        (duplicate + 0x40, __item),
    ] {
        memory.pointer(field, value);
    }
    memory.text(duplicate + 16, &format!("https://assetdelivery.roblox.com/v1/asset/?id={__id}"));
    assert!(load(&memory, root, __id, &image).is_err());
    memory.pointer(__cache + fields::__count, 0);
    memory.pointer(__head, __head);
    memory.pointer(__head + 8, __head);
    assert!(load(&memory, root, __id, &image).is_err());

}

#[test]
fn rejects_rtti_from_a_different_module() {

    let (memory, root, image) = fixture();
    let locator = __base + 0x640;
    memory.put(locator + 20, &0_u32.to_le_bytes());
    assert!(load(&memory, root, __id, &image).is_err());

}

#[test]
fn reads_asset_id_uri_without_accepting_a_prefix_match() {

    let (memory, root, image) = fixture();
    memory.text(__node + 16, &format!("rbxassetid://{__id}"));
    assert!(load(&memory, root, __id, &image).is_ok());
    assert!(load(&memory, root, __id / 10, &image).is_err());

}

#[test]
fn locates_the_current_cache_vtable_from_module_rtti() {

    let (memory, _, image) = fixture();
    let tables = cache_vtables(&memory, &image, std::slice::from_ref(&image));
    assert_eq!(tables, vec![__base + 0x200]);
    assert_eq!(
        scan(
            &memory,
            &[__cache..__cache + 0x100],
            &tables[0].to_le_bytes(),
            8
        ),
        vec![__cache],
    );

}

#[test]
#[ignore = "requires a verified live target and an explicit A7OMIC_LIVE_MESH_ID"]
fn live_resident_mesh_lru() {

    let id: u64 = std::env::var("A7OMIC_LIVE_MESH_ID")
        .expect("set A7OMIC_LIVE_MESH_ID to an observed resident asset ID")
        .parse()
        .unwrap();
    let auth = crate::auth::AuthControl::default();
    let process = crate::process::TargetProcess::attach(crate::auth_services::AuthService::new(auth)).unwrap();
    let fake: usize = process.read(process.module_base + crate::offsets::fake_data_model::__pointer).unwrap();
    let data_model: usize = process.read(fake + crate::offsets::fake_data_model::__real_data_model).unwrap();
    let image = process.module_base..process.module_base.checked_add(process.module_size).unwrap();
    let image_regions = process
        .readable_regions(image.clone(), false)
        .into_iter()
        .map(|region| region.base..region.base + region.size)
        .collect::<Vec<_>>();
    let private_regions = process
        .readable_regions(0x1_0000..0x8000_0000_0000, true)
        .into_iter()
        .map(|region| region.base..region.base + region.size)
        .collect::<Vec<_>>();
    let caches = discover(&process, data_model, &image, &image_regions, &private_regions);
    let mesh = caches
        .into_iter()
        .find_map(|cache| load(&process, cache, id, &image).ok())
        .expect("exact resident mesh did not decode");
    eprintln!(
        "resident_mesh_lru: pid={} version={} asset_id={} vertices={} triangles={}",
        process.pid,
        process.version,
        id,
        mesh.vertices.len(),
        mesh.indices.len() / 3
    );
    assert!(mesh.vertices.len() > 2 && mesh.indices.len() >= 3);

}
