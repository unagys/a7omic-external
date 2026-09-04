use std::ops::Range;

use crate::offsets::mesh_content_provider as fields;
use crate::process::read_value;

use super::{Instance, MeshAsset, ProcessIo, asset_id, heap_address, read_file_mesh, read_string};

const __MAX_NODES: usize = 8192;
const __RTTI_BYTES: usize = 1024;
const __SCAN_BYTES: usize = 1024 * 1024;
const __LOCAL_SCAN_RADIUS: usize = 512 * 1024 * 1024;
const __CACHE_RTTI: &[u8] = b".?AV?$MemEnforcedLRUCache@";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Root {
    pub(super) cache: usize,
    provider: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Header {
    head: usize,
    count: usize,
    first: usize,
    last: usize,
}

struct Entry {
    header: Header,
    node: usize,
    links: [usize; 2],
    key: String,
    pointers: [usize; 4],
}

pub(super) fn discover(
    process: &dyn ProcessIo,
    anchor: usize,
    image: &Range<usize>,
    image_regions: &[Range<usize>],
    private_regions: &[Range<usize>],
) -> Vec<Root> {

    let mut instance = Instance::new(process, anchor);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..64 {
        if !heap_address(instance.address) || !seen.insert(instance.address) {
            return Vec::new();
        }
        let Ok(parent) = instance.parent() else { return Vec::new(); };
        let Some(parent) = parent else { break; };
        instance = parent;
    }
    if instance.class().ok().is_none_or(|name| name.as_str() != "DataModel") {
        return Vec::new();
    }
    let mut provider = None;
    let Ok(children) = instance.children_complete(1024) else { return Vec::new(); };
    for child in children {
        let Ok(class) = child.class() else { continue; };
        if class.as_str() != "MeshContentProvider" { continue; }
        if provider.replace(child.address).is_some() { return Vec::new(); }
    }
    let Some(provider) = provider else { return Vec::new(); };
    let tables = cache_vtables(process, image, image_regions);
    let local_start = provider.saturating_sub(__LOCAL_SCAN_RADIUS);
    let local_end = provider.saturating_add(__LOCAL_SCAN_RADIUS);
    let local_regions = private_regions.iter().filter_map(|region| {
        let start = region.start.max(local_start);
        let end = region.end.min(local_end);
        (start < end).then_some(start..end)
    }).collect::<Vec<_>>();
    let mut roots = roots_for_regions(process, provider, image, &tables, &local_regions);
    if roots.is_empty() {
        roots = roots_for_regions(process, provider, image, &tables, private_regions);
    }
    roots.sort_unstable_by_key(|root| {
        std::cmp::Reverse(header(process, root.cache).map_or(0, |value| value.count))
    });
    roots.dedup_by_key(|root| root.cache);
    roots

}

fn roots_for_regions(
    process: &dyn ProcessIo,
    provider: usize,
    image: &Range<usize>,
    tables: &[usize],
    regions: &[Range<usize>],
) -> Vec<Root> {

    tables
        .iter()
        .flat_map(|table| scan(process, regions, &table.to_le_bytes(), 8))
        .map(|cache| Root { provider, cache })
        .filter(|root| current(process, *root, image))
        .collect()

}

pub(super) fn load(
    process: &dyn ProcessIo, root: Root, id: u64, image: &Range<usize>,
) -> Result<MeshAsset, String> {

    let entry = find(process, root, id, image)
        .ok_or_else(|| format!("mesh {id} is not in the current typed mesh cache"))?;
    let mesh = read_file_mesh(process, entry.pointers[2])?;
    if !entry_current(process, root, &entry, image) {
        return Err("resident mesh identity changed during the read".into());
    }
    Ok(mesh)

}

fn find(process: &dyn ProcessIo, root: Root, id: u64, image: &Range<usize>) -> Option<Entry> {

    if id == 0 || !current(process, root, image) { return None; }
    let header = header(process, root.cache)?;
    let mut node = header.first;
    let mut previous = header.head;
    let mut seen = std::collections::HashSet::new();
    let mut found = None;
    for _ in 0..header.count {
        if node == header.head || !heap_address(node) || !seen.insert(node) { return None; }
        let links = [ptr(process, node, 0)?, ptr(process, node, 8)?];
        if links[1] != previous { return None; }
        let key = read_string(process, node.checked_add(fields::ASSET_ID)?).ok()?;
        if asset_id(&key).or_else(|| key.parse::<u64>().ok()) == Some(id) {
            let pointers = pointers(process, node, image)?;
            let entry = Entry { header, node, links, key, pointers };
            if found.replace(entry).is_some() { return None; }
        }
        previous = node;
        node = links[0];
    }
    if node != header.head || previous != header.last { return None; }
    found.filter(|entry| entry_current(process, root, entry, image))

}

fn header(process: &dyn ProcessIo, cache: usize) -> Option<Header> {

    let head = ptr(process, cache, fields::HEAD)?;
    let count = ptr(process, cache, fields::COUNT)?;
    if !heap_address(head) || count > __MAX_NODES { return None; }
    let first = ptr(process, head, 0)?;
    let last = ptr(process, head, 8)?;
    if !heap_address(first) || !heap_address(last)
        || (count == 0 && (first != head || last != head))
    { return None; }
    Some(Header { head, count, first, last })

}

pub(super) fn current(process: &dyn ProcessIo, root: Root, image: &Range<usize>) -> bool {

    heap_address(root.provider) && heap_address(root.cache)
        && rtti(process, root.provider, image).is_some_and(|name| name == ".?AVMeshContentProvider@RBX@@")
        && rtti(process, root.cache, image).is_some_and(|name|
            name.contains("MemEnforcedLRUCache@") && name.contains("CachedItem@CacheableContentProvider@"))
        && header(process, root.cache).is_some_and(|value| value.count > 0)

}

fn cache_vtables(
    process: &dyn ProcessIo,
    image: &Range<usize>,
    image_regions: &[Range<usize>],
) -> Vec<usize> {

    let mut tables = std::collections::HashSet::new();
    for name in scan(process, image_regions, __CACHE_RTTI, 1) {
        let Some(text) = ascii(process, name) else { continue; };
        if !text.contains("CachedItem@CacheableContentProvider@") { continue; }
        let Some(descriptor) = name.checked_sub(16) else { continue; };
        let Ok(type_rva) = u32::try_from(descriptor.saturating_sub(image.start)) else { continue; };
        for field in scan(process, image_regions, &type_rva.to_le_bytes(), 4) {
            let Some(locator) = field.checked_sub(12) else { continue; };
            if read_value::<u32>(process, locator).ok() != Some(1)
                || read_value::<u32>(process, locator + 20).ok().map(|value| value as usize)
                    != locator.checked_sub(image.start)
            {
                continue;
            }
            for slot in scan(process, image_regions, &locator.to_le_bytes(), 8) {
                if let Some(table) = slot.checked_add(8)
                    && image.contains(&table)
                {
                    tables.insert(table);
                }
            }
        }
    }
    tables.into_iter().collect()

}

fn scan(
    process: &dyn ProcessIo,
    regions: &[Range<usize>],
    needle: &[u8],
    stride: usize,
) -> Vec<usize> {

    if needle.is_empty() || stride == 0 { return Vec::new(); }
    let mut found = std::collections::HashSet::new();
    for region in regions {
        let mut address = region.start;
        while address < region.end {
            let step = (region.end - address).min(__SCAN_BYTES);
            let length = (region.end - address).min(step.saturating_add(needle.len() - 1));
            let mut bytes = vec![0_u8; length];
            if process.read_bytes(address, &mut bytes).is_ok() && length >= needle.len() {
                let limit = if address + step < region.end {
                    step.min(length - needle.len() + 1)
                } else {
                    length - needle.len() + 1
                };
                for index in (0..limit).step_by(stride) {
                    if bytes[index..].starts_with(needle) {
                        found.insert(address + index);
                    }
                }
            }
            address = address.saturating_add(step);
        }
    }
    found.into_iter().collect()

}

fn ascii(process: &dyn ProcessIo, address: usize) -> Option<String> {

    let mut bytes = [0_u8; __RTTI_BYTES];
    process.read_bytes(address, &mut bytes).ok()?;
    let end = bytes.iter().position(|byte| *byte == 0)?;
    std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)

}

fn entry_current(process: &dyn ProcessIo, root: Root, entry: &Entry, image: &Range<usize>) -> bool {

    current(process, root, image)
        && header(process, root.cache) == Some(entry.header)
        && ptr(process, entry.node, 0) == Some(entry.links[0])
        && ptr(process, entry.node, 8) == Some(entry.links[1])
        && ptr(process, entry.links[0], 8) == Some(entry.node)
        && ptr(process, entry.links[1], 0) == Some(entry.node)
        && entry.node.checked_add(fields::ASSET_ID)
            .and_then(|address| read_string(process, address).ok()).as_ref() == Some(&entry.key)
        && pointers(process, entry.node, image) == Some(entry.pointers)

}

fn pointers(process: &dyn ProcessIo, node: usize, image: &Range<usize>) -> Option<[usize; 4]> {

    let item = ptr(process, node, fields::CACHED_ITEM)?;
    let item_ref = ptr(process, node, fields::CACHED_ITEM_REF)?;
    if !heap_address(item_ref) || item != item_ref.checked_add(0x18)?
        || !rtti(process, item_ref, image)?.contains("CachedItem@CacheableContentProvider@")
    { return None; }
    let mesh = ptr(process, item_ref, fields::MESH_DATA)?;
    let mesh_ref = ptr(process, item_ref, fields::MESH_DATA_REF)?;
    if !heap_address(mesh_ref) || mesh != mesh_ref.checked_add(0x18)?
        || !rtti(process, mesh_ref, image)?.contains("FileMeshData@RBX@@")
    { return None; }
    Some([item, item_ref, mesh, mesh_ref])

}

fn ptr(process: &dyn ProcessIo, address: usize, offset: usize) -> Option<usize> {

    read_value(process, address.checked_add(offset)?).ok()

}

fn rtti(process: &dyn ProcessIo, object: usize, image: &Range<usize>) -> Option<String> {

    let table = ptr(process, object, 0)?;
    if !image.contains(&table) || table % 8 != 0 { return None; }
    let locator = ptr(process, table.checked_sub(8)?, 0)?;
    if !image.contains(&locator) || locator.checked_add(24)? > image.end { return None; }
    if read_value::<u32>(process, locator).ok()? != 1 { return None; }
    let type_rva = read_value::<u32>(process, locator + 12).ok()? as usize;
    let self_rva = read_value::<u32>(process, locator + 20).ok()? as usize;
    if locator.checked_sub(self_rva)? != image.start { return None; }
    let address = image.start.checked_add(type_rva)?.checked_add(16)?;
    if !image.contains(&address) || address.checked_add(__RTTI_BYTES)? > image.end { return None; }
    let mut bytes = [0_u8; __RTTI_BYTES];
    process.read_bytes(address, &mut bytes).ok()?;
    let end = bytes.iter().position(|byte| *byte == 0)?;
    std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)

}

#[cfg(test)]
#[path = "__mesh_lru_tests.rs"]
mod tests;
